//! Media Library catalog querying, metadata inspection, incremental scanner, and watch history endpoints (`FR-MED-001`..`008`).

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path as FsPath, PathBuf},
    sync::Arc,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::{
        header::{self, HeaderName, HeaderValue},
        HeaderMap, StatusCode,
    },
    response::{IntoResponse, Response},
    routing::{delete, get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::sync::Semaphore;
use umh_media::{
    catalog::{generate_sort_title, parse_episode_numbers, sanitize_title, MediaCatalog},
    error::MediaError,
    metadata::{resolve_episode_metadata, resolve_movie_metadata, resolve_track_metadata},
    models::{
        AudioStreamSummary, Book, MediaDomain, MediaVersion, Movie, Photo, Season, Series, Track,
    },
    nfo::parse_nfo,
    probe::MediaProber,
    r2_cache::{R2AssetKind, R2AssetMirror},
    scanner::{QuarantineEntry, ScannerPhase},
    sidecar::scan_sidecars_from_entries,
    taxonomy::{
        AudioChannels, AudioCodec, ContentRating, Genre, HdrFormat, ResolutionLabel, SeriesStatus,
    },
};
use umh_storage::MediaSearchFilter;

use crate::{
    middleware::{
        acl::{
            can_read_file_path, can_read_media_id, filter_movie_for_user, filter_series_for_user,
        },
        auth::{AuthenticatedSession, RequireAdmin},
        error::ApiErrorResponse,
    },
    routes::{
        enrich::{
            apply_series_sidecars_and_nfo, cache_local_artwork_file, enrich_movie_from_tmdb,
            enrich_series_from_tmdb, read_cached_or_local_artwork, tmdb_api_key,
        },
        streaming::{authenticate_stream_request, StreamAuthQuery},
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

/// Query parameters for unified search (`GET /api/v1/search` & `/api/v1/media/search`).
#[derive(Debug, Clone, Deserialize, Default)]
pub struct SearchQueryParams {
    /// Free-text search term (optional when filtering purely by facets/tags).
    #[serde(default)]
    pub q: String,
    /// Optional domain filter (`movie`, `series`, `track`, `photo`, `all`).
    pub domain: Option<String>,
    /// Optional genre filter.
    pub genre: Option<String>,
    /// Optional release/air year filter.
    pub year: Option<i32>,
    /// Optional resolution filter (`4K`, `1080p`, `720p`, `480p`).
    pub resolution: Option<String>,
    /// Optional custom user tag filter.
    pub tag: Option<String>,
    /// Optional video/audio codec filter (`h264`, `hevc`, `av1`, etc.).
    pub codec: Option<String>,
    /// Maximum result count per query (default 100, capped at 500).
    pub limit: Option<u32>,
}

/// Facet summary returned alongside unified search results.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SearchFacetsSummary {
    /// Distinct genres across indexed catalog.
    pub genres: Vec<String>,
    /// Distinct release years (descending).
    pub years: Vec<i32>,
    /// Distinct video resolutions.
    pub resolutions: Vec<String>,
    /// Distinct normalized codecs.
    pub codecs: Vec<String>,
    /// Custom tags attached by the current user profile.
    pub tags: Vec<String>,
}

/// Unified cross-domain search response (`FR-MED-004`, `Subphase 3.2.1`).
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
    /// Available facets for filtering.
    #[serde(default)]
    pub facets: SearchFacetsSummary,
    /// Total matched items across domains.
    #[serde(default)]
    pub total: usize,
    /// Server-side query latency in milliseconds.
    #[serde(default)]
    pub elapsed_ms: f64,
    /// Active search execution engine (`sqlite_fts5` or `in_memory`).
    #[serde(default)]
    pub engine: String,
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

fn epoch_secs_to_rfc3339(secs: u64) -> String {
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

/// Handler to list indexed movies: `GET /api/v1/media/movies` (`FR-MED-001`, `FR-MED-004`).
pub async fn list_movies(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Query(params): Query<MovieQueryParams>,
) -> Result<Response, ApiErrorResponse> {
    let mut movies: Vec<Movie> = {
        let catalog = state
            .media_catalog
            .read()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;

        if let Some(ref genre_str) = params.genre {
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
        }
    };

    if let Ok(proj) = state.federated_catalog.read() {
        for fed_movies in proj.movies_by_node.values() {
            for m in fed_movies {
                if let Some(ref genre_str) = params.genre {
                    if let Some(genre) = Genre::from_str_loose(genre_str) {
                        if !m.genres.contains(&genre) {
                            continue;
                        }
                    } else {
                        continue;
                    }
                }
                if let Some(max_age) = params.max_age {
                    if m.content_rating.recommended_min_age() > max_age {
                        continue;
                    }
                }
                movies.push(m.clone());
            }
        }
    }

    if let Some(ref q) = params.q {
        let q_lower = q.to_lowercase();
        movies.retain(|m| {
            m.title.to_lowercase().contains(&q_lower)
                || m.sort_title.to_lowercase().contains(&q_lower)
        });
    }

    let movies: Vec<Movie> = movies
        .into_iter()
        .filter_map(|m| filter_movie_for_user(&state, session.account_id(), session.role(), m))
        .collect();

    Ok((StatusCode::OK, Json(movies)).into_response())
}

/// Handler to retrieve a single movie: `GET /api/v1/media/movies/:id`.
pub async fn get_movie(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<String>,
) -> Result<Response, ApiErrorResponse> {
    let movie = if crate::routes::federation::is_federated_media_id(&id) {
        state
            .federated_catalog
            .read()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?
            .movies_by_node
            .values()
            .flat_map(|v| v.iter())
            .find(|m| m.id == id)
            .cloned()
            .ok_or_else(|| ApiErrorResponse::not_found(format!("Movie '{id}' not found")))?
    } else {
        let catalog = state
            .media_catalog
            .read()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;

        catalog
            .get_movie(&id)
            .cloned()
            .ok_or_else(|| ApiErrorResponse::not_found(format!("Movie '{id}' not found")))?
    };

    let filtered = filter_movie_for_user(&state, session.account_id(), session.role(), movie)
        .ok_or_else(|| {
            ApiErrorResponse::forbidden(
                "MEDIA_ACL_DENIED",
                format!("You do not have permission to access movie '{id}'"),
            )
        })?;

    Ok((StatusCode::OK, Json(filtered)).into_response())
}

/// Handler to list indexed TV series: `GET /api/v1/media/series`.
pub async fn list_series(
    State(state): State<AppState>,
    session: AuthenticatedSession,
) -> Result<Response, ApiErrorResponse> {
    let mut raw_series: Vec<Series> = {
        let catalog = state
            .media_catalog
            .read()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
        catalog.all_series().into_iter().cloned().collect()
    };
    if let Ok(proj) = state.federated_catalog.read() {
        for fed_series in proj.series_by_node.values() {
            raw_series.extend(fed_series.iter().cloned());
        }
    }

    let series: Vec<Series> = raw_series
        .into_iter()
        .filter_map(|s| filter_series_for_user(&state, session.account_id(), session.role(), s))
        .collect();
    Ok((StatusCode::OK, Json(series)).into_response())
}

/// Handler to retrieve a single TV series: `GET /api/v1/media/series/:id`.
pub async fn get_series(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(id): Path<String>,
) -> Result<Response, ApiErrorResponse> {
    let series = if crate::routes::federation::is_federated_media_id(&id) {
        state
            .federated_catalog
            .read()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?
            .series_by_node
            .values()
            .flat_map(|v| v.iter())
            .find(|s| s.id == id)
            .cloned()
            .ok_or_else(|| ApiErrorResponse::not_found(format!("Series '{id}' not found")))?
    } else {
        let catalog = state
            .media_catalog
            .read()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;

        catalog
            .get_series(&id)
            .cloned()
            .ok_or_else(|| ApiErrorResponse::not_found(format!("Series '{id}' not found")))?
    };

    let filtered = filter_series_for_user(&state, session.account_id(), session.role(), series)
        .ok_or_else(|| {
            ApiErrorResponse::forbidden(
                "MEDIA_ACL_DENIED",
                format!("You do not have permission to access series '{id}'"),
            )
        })?;

    Ok((StatusCode::OK, Json(filtered)).into_response())
}

/// Handler to list music tracks: `GET /api/v1/media/tracks`.
pub async fn list_tracks(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Query(params): Query<TrackQueryParams>,
) -> Result<Response, ApiErrorResponse> {
    let mut tracks: Vec<Track> = {
        let catalog = state
            .media_catalog
            .read()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;

        if let Some(ref artist) = params.artist {
            catalog
                .tracks_by_artist(artist)
                .into_iter()
                .cloned()
                .collect()
        } else {
            catalog.all_tracks().into_iter().cloned().collect()
        }
    };

    if let Ok(proj) = state.federated_catalog.read() {
        for fed_tracks in proj.tracks_by_node.values() {
            for t in fed_tracks {
                if let Some(ref artist) = params.artist {
                    if !t.artist.to_lowercase().contains(&artist.to_lowercase()) {
                        continue;
                    }
                }
                tracks.push(t.clone());
            }
        }
    }

    tracks.retain(|t| can_read_file_path(&state, session.account_id(), session.role(), &t.file_id));
    Ok((StatusCode::OK, Json(tracks)).into_response())
}

/// Handler to list photos: `GET /api/v1/media/photos`.
pub async fn list_photos(
    State(state): State<AppState>,
    session: AuthenticatedSession,
) -> Result<Response, ApiErrorResponse> {
    let mut photos: Vec<Photo> = {
        let catalog = state
            .media_catalog
            .read()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
        catalog.all_photos().into_iter().cloned().collect()
    };
    if let Ok(proj) = state.federated_catalog.read() {
        for fed_photos in proj.photos_by_node.values() {
            photos.extend(fed_photos.iter().cloned());
        }
    }

    photos.retain(|p| can_read_file_path(&state, session.account_id(), session.role(), &p.file_id));
    Ok((StatusCode::OK, Json(photos)).into_response())
}

fn resolution_label_tag(res: &ResolutionLabel) -> String {
    match res {
        ResolutionLabel::Res4320p_8K => "8K".to_string(),
        ResolutionLabel::Res2160p_4K => "4K".to_string(),
        ResolutionLabel::Res1440p => "1440p".to_string(),
        ResolutionLabel::Res1080p => "1080p".to_string(),
        ResolutionLabel::Res720p => "720p".to_string(),
        ResolutionLabel::Res480p => "480p".to_string(),
        ResolutionLabel::ResOther(_, h) => format!("{h}p"),
    }
}

fn collect_search_facets(
    state: &AppState,
    profile_id: &str,
    catalog: &MediaCatalog,
) -> SearchFacetsSummary {
    let mut genres = BTreeSet::new();
    let mut years = BTreeSet::new();
    let mut resolutions = BTreeSet::new();
    let mut codecs = BTreeSet::new();

    for m in catalog.all_movies() {
        for g in &m.genres {
            genres.insert(g.display_name().to_string());
        }
        if let Some(y) = m.release_year {
            years.insert(y);
        }
        for v in &m.versions {
            resolutions.insert(resolution_label_tag(&v.resolution));
            if !v.video_codec.trim().is_empty() {
                codecs.insert(v.video_codec.to_lowercase());
            }
        }
    }
    for s in catalog.all_series() {
        for g in &s.genres {
            genres.insert(g.display_name().to_string());
        }
        if let Some(y) = s.first_aired_year {
            years.insert(y);
        }
        for sec in &s.seasons {
            for ep in &sec.episodes {
                for v in &ep.versions {
                    resolutions.insert(resolution_label_tag(&v.resolution));
                    if !v.video_codec.trim().is_empty() {
                        codecs.insert(v.video_codec.to_lowercase());
                    }
                }
            }
        }
    }
    for t in catalog.all_tracks() {
        for g in &t.genres {
            genres.insert(g.display_name().to_string());
        }
        if let Some(y) = t.release_year {
            years.insert(y);
        }
    }

    let mut tag_set = BTreeSet::new();
    if let Ok(tags_map) = state.user_tags.read() {
        for ((pid, _), vals) in tags_map.iter() {
            if pid == profile_id {
                for t in vals {
                    tag_set.insert(t.clone());
                }
            }
        }
    }

    SearchFacetsSummary {
        genres: genres.into_iter().collect(),
        years: years.into_iter().rev().collect(),
        resolutions: resolutions.into_iter().collect(),
        codecs: codecs.into_iter().collect(),
        tags: tag_set.into_iter().collect(),
    }
}

/// Handler for unified cross-domain FTS5 & faceted search:
/// `GET /api/v1/search` and `GET /api/v1/media/search` (`FR-MED-004`, `Subphase 3.2.1`).
pub async fn search_media(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Query(params): Query<SearchQueryParams>,
) -> Result<Response, ApiErrorResponse> {
    let t0 = Instant::now();
    let profile_id = session
        .profile_id()
        .unwrap_or_else(|| session.account_id())
        .to_string();
    let q_trim = params.q.trim().to_string();
    let domain_filter = params
        .domain
        .as_deref()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty() && s != "all");
    let genre_filter = params
        .genre
        .as_deref()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty());
    let res_filter = params
        .resolution
        .as_deref()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty());
    let tag_filter = params
        .tag
        .as_deref()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty());
    let codec_filter = params
        .codec
        .as_deref()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty());
    let limit = params.limit.unwrap_or(100).clamp(1, 500);

    let mut response = UnifiedSearchResponse::default();
    let facets = {
        let catalog = state
            .media_catalog
            .read()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
        collect_search_facets(&state, &profile_id, &catalog)
    };
    response.facets = facets;

    let profile_tags_snapshot: std::collections::HashMap<String, Vec<String>> = state
        .user_tags
        .read()
        .map(|m| {
            m.iter()
                .filter(|((pid, _), _)| pid == &profile_id)
                .map(|((_, eid), tags)| (eid.clone(), tags.clone()))
                .collect()
        })
        .unwrap_or_default();

    let mut used_fts5 = false;
    if let Some(search_repo) = state.media_search_repo() {
        let fts_domain = domain_filter.as_deref().map(|d| match d {
            "movies" | "movie" => "Movie".to_string(),
            "series" | "tv" => "Series".to_string(),
            "tracks" | "track" | "music" => "Track".to_string(),
            "photos" | "photo" => "Photo".to_string(),
            other => other.to_string(),
        });
        let filter = MediaSearchFilter {
            q: if q_trim.is_empty() {
                None
            } else {
                Some(q_trim.clone())
            },
            domain: fts_domain,
            genre: genre_filter.clone(),
            year: params.year,
            resolution: res_filter.clone(),
            tag: tag_filter.clone(),
            profile_id: Some(profile_id.clone()),
            codec: codec_filter.clone(),
            limit,
        };
        if let Ok(hits) = search_repo.query_media(&filter).await {
            used_fts5 = true;
            let catalog = state
                .media_catalog
                .read()
                .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
            for hit in hits {
                match hit.domain.as_str() {
                    "Movie" => {
                        if let Some(m) = catalog.get_movie(&hit.entity_id).cloned() {
                            if let Some(filtered) = filter_movie_for_user(
                                &state,
                                session.account_id(),
                                session.role(),
                                m,
                            ) {
                                response.movies.push(filtered);
                            }
                        }
                    }
                    "Series" => {
                        if let Some(s) = catalog.get_series(&hit.entity_id).cloned() {
                            if let Some(filtered) = filter_series_for_user(
                                &state,
                                session.account_id(),
                                session.role(),
                                s,
                            ) {
                                response.series.push(filtered);
                            }
                        }
                    }
                    "Track" => {
                        if let Some(t) = catalog
                            .all_tracks()
                            .into_iter()
                            .find(|t| t.id == hit.entity_id)
                            .cloned()
                        {
                            if can_read_file_path(
                                &state,
                                session.account_id(),
                                session.role(),
                                &t.file_id,
                            ) {
                                response.tracks.push(t);
                            }
                        }
                    }
                    "Photo" => {
                        if let Some(p) = catalog
                            .all_photos()
                            .into_iter()
                            .find(|p| p.id == hit.entity_id)
                            .cloned()
                        {
                            if can_read_file_path(
                                &state,
                                session.account_id(),
                                session.role(),
                                &p.file_id,
                            ) {
                                response.photos.push(p);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    if !used_fts5 {
        let (raw_movies, raw_series, raw_tracks, raw_photos) = {
            let catalog = state
                .media_catalog
                .read()
                .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
            (
                catalog
                    .all_movies()
                    .into_iter()
                    .cloned()
                    .collect::<Vec<_>>(),
                catalog
                    .all_series()
                    .into_iter()
                    .cloned()
                    .collect::<Vec<_>>(),
                catalog
                    .all_tracks()
                    .into_iter()
                    .cloned()
                    .collect::<Vec<_>>(),
                catalog
                    .all_photos()
                    .into_iter()
                    .cloned()
                    .collect::<Vec<_>>(),
            )
        };
        let ql = q_trim.to_lowercase();
        let allow_movie = domain_filter
            .as_deref()
            .is_none_or(|d| d == "movie" || d == "movies");
        let allow_series = domain_filter
            .as_deref()
            .is_none_or(|d| d == "series" || d == "tv");
        let allow_track = domain_filter
            .as_deref()
            .is_none_or(|d| d == "track" || d == "tracks" || d == "music");
        let allow_photo = domain_filter
            .as_deref()
            .is_none_or(|d| d == "photo" || d == "photos");

        if allow_movie {
            for movie in raw_movies {
                let tags = profile_tags_snapshot
                    .get(&movie.id)
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);
                let text_ok = ql.is_empty()
                    || movie.title.to_lowercase().contains(&ql)
                    || movie.sort_title.to_lowercase().contains(&ql)
                    || movie
                        .overview
                        .as_deref()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(&ql)
                    || movie
                        .cast
                        .iter()
                        .any(|c| c.name.to_lowercase().contains(&ql))
                    || movie
                        .directors
                        .iter()
                        .any(|d| d.to_lowercase().contains(&ql))
                    || movie
                        .genres
                        .iter()
                        .any(|g| format!("{g:?}").to_lowercase().contains(&ql))
                    || movie.file_id.to_lowercase().contains(&ql)
                    || tags.iter().any(|t| t.contains(&ql));
                let genre_ok = genre_filter.as_deref().is_none_or(|g| {
                    movie
                        .genres
                        .iter()
                        .any(|mg| format!("{mg:?}").to_lowercase().contains(g))
                });
                let year_ok = params.year.is_none_or(|y| movie.release_year == Some(y));
                let res_ok = res_filter.as_deref().is_none_or(|r| {
                    movie
                        .versions
                        .iter()
                        .any(|v| resolution_label_tag(&v.resolution).to_lowercase() == r)
                });
                let codec_ok = codec_filter.as_deref().is_none_or(|c| {
                    movie
                        .versions
                        .iter()
                        .any(|v| v.video_codec.to_lowercase() == c)
                });
                let tag_ok = tag_filter
                    .as_deref()
                    .is_none_or(|tg| tags.iter().any(|t| t == tg));

                if text_ok && genre_ok && year_ok && res_ok && codec_ok && tag_ok {
                    if let Some(m) =
                        filter_movie_for_user(&state, session.account_id(), session.role(), movie)
                    {
                        response.movies.push(m);
                    }
                }
            }
        }

        if allow_series {
            for series in raw_series {
                let tags = profile_tags_snapshot
                    .get(&series.id)
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);
                let text_ok = ql.is_empty()
                    || series.title.to_lowercase().contains(&ql)
                    || series.sort_title.to_lowercase().contains(&ql)
                    || series
                        .overview
                        .as_deref()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(&ql)
                    || series
                        .genres
                        .iter()
                        .any(|g| format!("{g:?}").to_lowercase().contains(&ql))
                    || tags.iter().any(|t| t.contains(&ql));
                let genre_ok = genre_filter.as_deref().is_none_or(|g| {
                    series
                        .genres
                        .iter()
                        .any(|sg| format!("{sg:?}").to_lowercase().contains(g))
                });
                let year_ok = params
                    .year
                    .is_none_or(|y| series.first_aired_year == Some(y));
                let res_ok = res_filter.as_deref().is_none_or(|r| {
                    series.seasons.iter().any(|sec| {
                        sec.episodes.iter().any(|ep| {
                            ep.versions
                                .iter()
                                .any(|v| resolution_label_tag(&v.resolution).to_lowercase() == r)
                        })
                    })
                });
                let codec_ok = codec_filter.as_deref().is_none_or(|c| {
                    series.seasons.iter().any(|sec| {
                        sec.episodes.iter().any(|ep| {
                            ep.versions
                                .iter()
                                .any(|v| v.video_codec.to_lowercase() == c)
                        })
                    })
                });
                let tag_ok = tag_filter
                    .as_deref()
                    .is_none_or(|tg| tags.iter().any(|t| t == tg));

                if text_ok && genre_ok && year_ok && res_ok && codec_ok && tag_ok {
                    if let Some(s) =
                        filter_series_for_user(&state, session.account_id(), session.role(), series)
                    {
                        response.series.push(s);
                    }
                }
            }
        }

        if allow_track && res_filter.is_none() {
            for track in raw_tracks {
                let tags = profile_tags_snapshot
                    .get(&track.id)
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);
                let text_ok = ql.is_empty()
                    || track.title.to_lowercase().contains(&ql)
                    || track.artist.to_lowercase().contains(&ql)
                    || track.album.to_lowercase().contains(&ql)
                    || tags.iter().any(|t| t.contains(&ql));
                let genre_ok = genre_filter.as_deref().is_none_or(|g| {
                    track
                        .genres
                        .iter()
                        .any(|tg| format!("{tg:?}").to_lowercase().contains(g))
                });
                let year_ok = params.year.is_none_or(|y| track.release_year == Some(y));
                let codec_ok = codec_filter.as_deref().is_none_or(|c| c == "audio");
                let tag_ok = tag_filter
                    .as_deref()
                    .is_none_or(|tg| tags.iter().any(|t| t == tg));
                if text_ok
                    && genre_ok
                    && year_ok
                    && codec_ok
                    && tag_ok
                    && can_read_file_path(
                        &state,
                        session.account_id(),
                        session.role(),
                        &track.file_id,
                    )
                {
                    response.tracks.push(track);
                }
            }
        }

        if allow_photo && genre_filter.is_none() {
            for photo in raw_photos {
                let tags = profile_tags_snapshot
                    .get(&photo.id)
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);
                let text_ok = ql.is_empty()
                    || photo.title.to_lowercase().contains(&ql)
                    || photo
                        .camera_model
                        .as_deref()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(&ql)
                    || tags.iter().any(|t| t.contains(&ql));
                let year_ok = params.year.is_none_or(|y| {
                    photo
                        .date_taken
                        .as_deref()
                        .and_then(|d| d.get(0..4))
                        .and_then(|yr| yr.parse::<i32>().ok())
                        == Some(y)
                });
                let tag_ok = tag_filter
                    .as_deref()
                    .is_none_or(|tg| tags.iter().any(|t| t == tg));
                let res_ok = res_filter.as_deref().is_none_or(|r| {
                    let rl =
                        ResolutionLabel::from_dimensions(photo.width.max(1), photo.height.max(1));
                    resolution_label_tag(&rl).to_lowercase() == r
                });
                if text_ok
                    && year_ok
                    && tag_ok
                    && res_ok
                    && can_read_file_path(
                        &state,
                        session.account_id(),
                        session.role(),
                        &photo.file_id,
                    )
                {
                    response.photos.push(photo);
                }
            }
        }
    }

    // Merge matching federated catalog items across paired remote nodes (ACL filtered)
    if let Ok(proj) = state.federated_catalog.read() {
        let ql = q_trim.to_lowercase();
        let allow_movie = domain_filter
            .as_deref()
            .is_none_or(|d| d == "movie" || d == "movies");
        let allow_series = domain_filter
            .as_deref()
            .is_none_or(|d| d == "series" || d == "tv");
        let allow_track = domain_filter
            .as_deref()
            .is_none_or(|d| d == "track" || d == "tracks" || d == "music");
        let allow_photo = domain_filter
            .as_deref()
            .is_none_or(|d| d == "photo" || d == "photos");

        if allow_movie {
            for movie in proj.movies_by_node.values().flat_map(|v| v.iter()) {
                let text_ok = ql.is_empty()
                    || movie.title.to_lowercase().contains(&ql)
                    || movie.sort_title.to_lowercase().contains(&ql)
                    || movie
                        .genres
                        .iter()
                        .any(|g| format!("{g:?}").to_lowercase().contains(&ql));
                if text_ok {
                    if let Some(m) = filter_movie_for_user(
                        &state,
                        session.account_id(),
                        session.role(),
                        movie.clone(),
                    ) {
                        response.movies.push(m);
                    }
                }
            }
        }
        if allow_series {
            for series in proj.series_by_node.values().flat_map(|v| v.iter()) {
                let text_ok = ql.is_empty()
                    || series.title.to_lowercase().contains(&ql)
                    || series.sort_title.to_lowercase().contains(&ql);
                if text_ok {
                    if let Some(s) = filter_series_for_user(
                        &state,
                        session.account_id(),
                        session.role(),
                        series.clone(),
                    ) {
                        response.series.push(s);
                    }
                }
            }
        }
        if allow_track {
            for track in proj.tracks_by_node.values().flat_map(|v| v.iter()) {
                let text_ok = ql.is_empty()
                    || track.title.to_lowercase().contains(&ql)
                    || track.artist.to_lowercase().contains(&ql);
                if text_ok
                    && can_read_file_path(
                        &state,
                        session.account_id(),
                        session.role(),
                        &track.file_id,
                    )
                {
                    response.tracks.push(track.clone());
                }
            }
        }
        if allow_photo {
            for photo in proj.photos_by_node.values().flat_map(|v| v.iter()) {
                let text_ok = ql.is_empty() || photo.title.to_lowercase().contains(&ql);
                if text_ok
                    && can_read_file_path(
                        &state,
                        session.account_id(),
                        session.role(),
                        &photo.file_id,
                    )
                {
                    response.photos.push(photo.clone());
                }
            }
        }
    }

    response.total = response.movies.len()
        + response.series.len()
        + response.tracks.len()
        + response.photos.len()
        + response.books.len();
    response.elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
    response.engine = if used_fts5 {
        "sqlite_fts5".to_string()
    } else {
        "in_memory".to_string()
    };

    Ok((StatusCode::OK, Json(response)).into_response())
}

/// Extracts a clean television series title from an episodic filename stem.
fn extract_series_title(stem: &str, parent_dir_name: Option<&str>) -> String {
    let lower = stem.to_lowercase();
    let bytes = lower.as_bytes();
    let mut split_idx: Option<usize> = None;

    for i in 0..bytes.len() {
        if bytes[i] == b's' && i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit() {
            let mut s_end = i + 1;
            while s_end < bytes.len() && bytes[s_end].is_ascii_digit() {
                s_end += 1;
            }
            if s_end < bytes.len()
                && bytes[s_end] == b'e'
                && s_end + 1 < bytes.len()
                && bytes[s_end + 1].is_ascii_digit()
            {
                split_idx = Some(i);
                break;
            }
        }
        if bytes[i].is_ascii_digit() {
            let mut x_idx = i + 1;
            while x_idx < bytes.len() && bytes[x_idx].is_ascii_digit() {
                x_idx += 1;
            }
            if x_idx < bytes.len()
                && bytes[x_idx] == b'x'
                && x_idx + 1 < bytes.len()
                && bytes[x_idx + 1].is_ascii_digit()
            {
                split_idx = Some(i);
                break;
            }
        }
    }

    if let Some(idx) = split_idx {
        let prefix = sanitize_title(&stem[..idx]);
        if !prefix.is_empty() {
            return prefix;
        }
    }

    if let Some(parent) = parent_dir_name {
        let clean = sanitize_title(parent);
        if !clean.is_empty() && !clean.to_lowercase().starts_with("season") {
            return clean;
        }
    }

    let fallback = sanitize_title(stem);
    if fallback.is_empty() {
        "Unknown Series".to_string()
    } else {
        fallback
    }
}

/// Builds a fallback `MediaVersion` when FFprobe is absent or cannot extract video stream details.
fn fallback_media_version(version_id: &str, file_path: &str, host_id: &str) -> MediaVersion {
    let ext = FsPath::new(file_path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let video_codec = if file_path.to_lowercase().contains("x265")
        || file_path.to_lowercase().contains("hevc")
        || file_path.to_lowercase().contains("h265")
    {
        "hevc".to_string()
    } else if ext == "webm" {
        "vp9".to_string()
    } else {
        "h264".to_string()
    };

    MediaVersion {
        version_id: version_id.to_string(),
        file_id: file_path.to_string(),
        host_id: host_id.to_string(),
        resolution: ResolutionLabel::Res1080p,
        width: 1920,
        height: 1080,
        video_codec,
        bitrate_kbps: 4000,
        hdr: HdrFormat::Sdr,
        frame_rate: 24.0,
        audio_streams: vec![AudioStreamSummary {
            stream_index: 1,
            codec: AudioCodec::Aac,
            channels: AudioChannels::Stereo,
            language: Some("eng".into()),
            title: Some("Stereo Audio".into()),
            bitrate_kbps: Some(192),
            sample_rate_hz: Some(48000),
            is_default: true,
        }],
        subtitle_streams: vec![],
        edition: None,
    }
}

/// Executes a 2-phase bounded incremental media scan across enrolled storage roots (`FR-MED-001`, `FR-MED-005`).
///
/// When `force_rescan` is `false`, unchanged files whose OS modification timestamp matches the
/// previously indexed `mtime` are skipped without re-invoking `ffprobe`.
pub async fn run_media_scan(
    state: &AppState,
    target_path: Option<&str>,
    force_rescan: bool,
) -> Result<(usize, usize, usize, usize), ApiErrorResponse> {
    {
        let mut progress = state
            .scanner_progress
            .write()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
        progress.phase = ScannerPhase::Discovering;
        progress.total_discovered = 0;
        progress.total_probed = 0;
        progress.total_skipped = 0;
        progress.total_quarantined = 0;
        progress.quarantined.clear();
        progress.current_file = target_path.map(ToString::to_string);
    }

    // Determine target directories to scan
    let mut dirs_to_scan = Vec::new();
    if let Some(p) = target_path {
        dirs_to_scan.push(PathBuf::from(p));
    } else {
        for root in state.storage_manager.list_roots() {
            dirs_to_scan.push(PathBuf::from(&root.canonical_host_path));
        }
    }

    // Phase 1: Fast recursive filesystem discovery with incremental mtime filtering
    let known_mtimes = if force_rescan {
        std::collections::HashMap::new()
    } else {
        state
            .scanned_file_mtimes
            .read()
            .map(|m| m.clone())
            .unwrap_or_default()
    };

    let mut total_discovered: usize = 0;
    let mut skipped_count: usize = 0;
    let mut candidates: Vec<(PathBuf, MediaDomain, u64)> = Vec::new();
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
                        if let Some(domain) = MediaDomain::classify_extension(&ext) {
                            if matches!(
                                domain,
                                MediaDomain::Movie
                                    | MediaDomain::Series
                                    | MediaDomain::HomeVideo
                                    | MediaDomain::Music
                                    | MediaDomain::Photo
                            ) {
                                total_discovered += 1;
                                let mtime = tokio::fs::metadata(&path)
                                    .await
                                    .ok()
                                    .and_then(|m| m.modified().ok())
                                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                                    .map(|d| d.as_secs())
                                    .unwrap_or(0);
                                let file_key = path.to_string_lossy().to_string();
                                if !force_rescan
                                    && mtime > 0
                                    && known_mtimes.get(&file_key).copied() == Some(mtime)
                                {
                                    skipped_count += 1;
                                    continue;
                                }
                                candidates.push((path, domain, mtime));
                            }
                        }
                    }
                }
            }
        }
    }

    if let Ok(mut progress) = state.scanner_progress.write() {
        progress.phase = ScannerPhase::Probing;
        progress.total_discovered = total_discovered;
        progress.total_skipped = skipped_count;
    }

    // Phase 2: Bounded concurrent FFprobe extraction & domain classification
    let prober = Arc::new(MediaProber::default());
    let semaphore = Arc::new(Semaphore::new(4));
    let mut join_set = tokio::task::JoinSet::new();

    for (path, domain, mtime) in candidates {
        let prober_ref = Arc::clone(&prober);
        let permit_sem = Arc::clone(&semaphore);
        join_set.spawn(async move {
            let _permit = permit_sem.acquire_owned().await;
            let probe_res = if matches!(
                domain,
                MediaDomain::Movie
                    | MediaDomain::Series
                    | MediaDomain::HomeVideo
                    | MediaDomain::Music
            ) {
                Some(prober_ref.probe_file(&path).await)
            } else {
                None
            };
            (path, domain, mtime, probe_res)
        });
    }

    let host_id = state.device_keypair.device_id().to_string();
    let mut discovered_movies: Vec<Movie> = Vec::new();
    let mut discovered_series: BTreeMap<String, Series> = BTreeMap::new();
    let mut discovered_tracks: Vec<Track> = Vec::new();
    let mut discovered_photos: Vec<Photo> = Vec::new();
    let mut newly_indexed_mtimes: Vec<(String, u64)> = Vec::new();
    let mut quarantined: Vec<QuarantineEntry> = Vec::new();
    let mut probed_count: usize = 0;
    let mut dir_entries_cache: std::collections::HashMap<PathBuf, Vec<String>> =
        std::collections::HashMap::new();

    while let Some(joined) = join_set.join_next().await {
        let Ok((path, domain, mtime, probe_res)) = joined else {
            continue;
        };
        let file_str = path.to_string_lossy().to_string();
        let file_stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Untitled");
        let hash_hex = blake3::hash(file_str.as_bytes()).to_hex().to_string();
        let short_id = &hash_hex[..16];

        let probe_opt = match probe_res {
            Some(Ok(p)) => Some(p),
            Some(Err(MediaError::ProbeTimeout { timeout_secs, .. })) => {
                quarantined.push(QuarantineEntry {
                    file_path: file_str,
                    error_message: format!("FFprobe timed out after {timeout_secs}s"),
                    quarantined_at: now_rfc3339(),
                });
                continue;
            }
            Some(Err(MediaError::MalformedProbeOutput(err)))
            | Some(Err(MediaError::CorruptedMedia(err))) => {
                quarantined.push(QuarantineEntry {
                    file_path: file_str,
                    error_message: err,
                    quarantined_at: now_rfc3339(),
                });
                continue;
            }
            Some(Err(_)) | None => None,
        };

        probed_count += 1;
        newly_indexed_mtimes.push((file_str.clone(), mtime));

        match domain {
            MediaDomain::Music => {
                let track = resolve_track_metadata(
                    &format!("track-{short_id}"),
                    &file_str,
                    &file_str,
                    probe_opt.as_ref(),
                    None,
                );
                discovered_tracks.push(track);
            }
            MediaDomain::Photo => {
                let clean_title = sanitize_title(file_stem);
                let exif = umh_media::exif::parse_exif_from_file(&path);
                let fallback_iso = if mtime > 0 {
                    epoch_secs_to_rfc3339(mtime)
                } else {
                    epoch_secs_to_rfc3339(
                        SystemTime::now()
                            .duration_since(UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_secs(),
                    )
                };
                let has_gps = exif.has_gps();
                discovered_photos.push(Photo {
                    id: format!("photo-{short_id}"),
                    file_id: file_str.clone(),
                    title: if clean_title.is_empty() {
                        file_stem.to_string()
                    } else {
                        clean_title
                    },
                    date_taken: exif.date_taken.or(Some(fallback_iso)),
                    width: exif.width.unwrap_or(1920).max(1),
                    height: exif.height.unwrap_or(1080).max(1),
                    orientation: exif.orientation,
                    camera_make: exif.camera_make,
                    camera_model: exif.camera_model,
                    lens_model: exif.lens_model,
                    iso: exif.iso,
                    exposure_time_sec: exif.exposure_time_sec,
                    f_number: exif.f_number,
                    focal_length_mm: exif.focal_length_mm,
                    has_gps,
                    gps_latitude: exif.gps_latitude,
                    gps_longitude: exif.gps_longitude,
                    gps_altitude_m: exif.gps_altitude_m,
                    thumbnail_path: None,
                });
            }
            MediaDomain::Movie | MediaDomain::Series | MediaDomain::HomeVideo => {
                let sidecars = path.parent().map(|parent| {
                    let entries = dir_entries_cache
                        .entry(parent.to_path_buf())
                        .or_insert_with(|| {
                            std::fs::read_dir(parent)
                                .ok()
                                .into_iter()
                                .flatten()
                                .filter_map(|e| e.ok())
                                .map(|e| e.path().to_string_lossy().to_string())
                                .collect()
                        });
                    let slices: Vec<&str> = entries.iter().map(String::as_str).collect();
                    let fname = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(&file_str);
                    scan_sidecars_from_entries(fname, &slices)
                });
                if parse_episode_numbers(file_stem).is_some() {
                    let parent_name = path
                        .parent()
                        .and_then(|p| p.file_name())
                        .and_then(|n| n.to_str());
                    let series_title = extract_series_title(file_stem, parent_name);
                    let series_hash = blake3::hash(series_title.to_lowercase().as_bytes()).to_hex();
                    let series_id = format!("series-{}", &series_hash[..16]);

                    let nfo_doc = sidecars
                        .as_ref()
                        .and_then(|sc| sc.nfo.as_ref())
                        .and_then(|n| std::fs::read_to_string(&n.path).ok())
                        .and_then(|raw| parse_nfo(&raw).ok());

                    let mut episode = resolve_episode_metadata(
                        &format!("ep-{short_id}"),
                        &series_id,
                        &file_str,
                        &file_str,
                        &host_id,
                        probe_opt.as_ref(),
                        nfo_doc.as_ref().and_then(|d| d.as_episode()),
                        sidecars.as_ref(),
                    );
                    if episode.versions.is_empty() {
                        let ver_id = format!("ver-{short_id}");
                        episode
                            .versions
                            .push(fallback_media_version(&ver_id, &file_str, &host_id));
                    }

                    let season_num = episode.season_number;
                    let artwork_dir = state.artwork_dir();
                    let series_entry =
                        discovered_series
                            .entry(series_id.clone())
                            .or_insert_with(|| {
                                let mut s = Series {
                                    id: series_id.clone(),
                                    title: series_title.clone(),
                                    sort_title: generate_sort_title(&series_title),
                                    original_title: None,
                                    first_aired_year: None,
                                    overview: Some(format!(
                                        "Indexed television series: {series_title}"
                                    )),
                                    status: SeriesStatus::Continuing,
                                    content_rating: ContentRating::TVPG,
                                    genres: vec![],
                                    network: None,
                                    poster_path: None,
                                    backdrop_path: None,
                                    community_rating: None,
                                    seasons: Vec::new(),
                                };
                                apply_series_sidecars_and_nfo(&mut s, &path, &artwork_dir);
                                s
                            });
                    apply_series_sidecars_and_nfo(series_entry, &path, &artwork_dir);

                    if let Some(season) = series_entry
                        .seasons
                        .iter_mut()
                        .find(|s| s.season_number == season_num)
                    {
                        if let Some(existing_ep) =
                            season.episodes.iter_mut().find(|e| e.id == episode.id)
                        {
                            *existing_ep = episode;
                        } else {
                            season.episodes.push(episode);
                        }
                    } else {
                        series_entry.seasons.push(Season {
                            id: format!("{series_id}-s{season_num:02}"),
                            series_id: series_id.clone(),
                            season_number: season_num,
                            title: Some(if season_num == 0 {
                                "Specials".to_string()
                            } else {
                                format!("Season {season_num}")
                            }),
                            overview: None,
                            poster_path: None,
                            episodes: vec![episode],
                        });
                    }
                } else {
                    let nfo_doc = sidecars
                        .as_ref()
                        .and_then(|sc| sc.nfo.as_ref())
                        .and_then(|n| std::fs::read_to_string(&n.path).ok())
                        .and_then(|raw| parse_nfo(&raw).ok());

                    let mut movie = resolve_movie_metadata(
                        &file_str,
                        &file_str,
                        &host_id,
                        probe_opt.as_ref(),
                        nfo_doc.as_ref().and_then(|d| d.as_movie()),
                        sidecars.as_ref(),
                    );
                    if movie.versions.is_empty() {
                        let ver_id = format!("ver-{short_id}");
                        movie
                            .versions
                            .push(fallback_media_version(&ver_id, &file_str, &host_id));
                    }
                    let artwork_dir = state.artwork_dir();
                    if let Some(ref p) = movie.poster_path {
                        let _ = cache_local_artwork_file(&artwork_dir, &movie.id, "poster", p);
                    }
                    if let Some(ref b) = movie.backdrop_path {
                        let _ = cache_local_artwork_file(&artwork_dir, &movie.id, "backdrop", b);
                    }
                    discovered_movies.push(movie);
                }
            }
            _ => {}
        }
    }

    if tmdb_api_key().is_some() {
        for movie in &mut discovered_movies {
            if movie.poster_path.is_none() || movie.overview.is_none() {
                let _ = enrich_movie_from_tmdb(state, movie).await;
            }
        }
        for series in discovered_series.values_mut() {
            if series.poster_path.is_none() || series.genres.is_empty() {
                let _ = enrich_series_from_tmdb(state, series).await;
            }
        }
    }

    if let Ok(mut catalog) = state.media_catalog.write() {
        for m in discovered_movies {
            catalog.insert_movie(m);
        }
        for (_, mut new_series) in discovered_series {
            new_series.seasons.sort_by_key(|s| s.season_number);
            for season in &mut new_series.seasons {
                season
                    .episodes
                    .sort_by_key(|e| (e.season_number, e.episode_number));
            }
            if let Some(existing) = catalog.get_series(&new_series.id).cloned() {
                let mut merged = existing;
                if new_series.poster_path.is_some() {
                    merged.poster_path = new_series.poster_path;
                }
                if new_series.backdrop_path.is_some() {
                    merged.backdrop_path = new_series.backdrop_path;
                }
                if !new_series.genres.is_empty() {
                    merged.genres = new_series.genres;
                }
                if new_series.first_aired_year.is_some() {
                    merged.first_aired_year = new_series.first_aired_year;
                }
                if new_series.network.is_some() {
                    merged.network = new_series.network;
                }
                if new_series.community_rating.is_some() {
                    merged.community_rating = new_series.community_rating;
                }
                if let Some(ov) = new_series.overview {
                    if !ov.starts_with("Indexed television series:") {
                        merged.overview = Some(ov);
                    }
                }
                for incoming_season in new_series.seasons {
                    if let Some(existing_season) = merged
                        .seasons
                        .iter_mut()
                        .find(|s| s.season_number == incoming_season.season_number)
                    {
                        for ep in incoming_season.episodes {
                            if let Some(slot) =
                                existing_season.episodes.iter_mut().find(|e| e.id == ep.id)
                            {
                                *slot = ep;
                            } else {
                                existing_season.episodes.push(ep);
                            }
                        }
                        existing_season
                            .episodes
                            .sort_by_key(|e| (e.season_number, e.episode_number));
                    } else {
                        merged.seasons.push(incoming_season);
                    }
                }
                merged.seasons.sort_by_key(|s| s.season_number);
                catalog.insert_series(merged);
            } else {
                catalog.insert_series(new_series);
            }
        }
        for t in discovered_tracks {
            catalog.insert_track(t);
        }
        for p in discovered_photos {
            catalog.insert_photo(p);
        }
        catalog.consolidate_movie_versions();
    }

    if let Ok(mut mtimes) = state.scanned_file_mtimes.write() {
        for (path_key, mtime) in newly_indexed_mtimes {
            mtimes.insert(path_key, mtime);
        }
    }

    state.persist_catalog_snapshot_and_mtimes().await;

    let quarantine_count = quarantined.len();
    if let Ok(mut progress) = state.scanner_progress.write() {
        progress.total_discovered = total_discovered;
        progress.total_probed = probed_count;
        progress.total_skipped = skipped_count;
        progress.total_quarantined = quarantine_count;
        progress.quarantined = quarantined;
        progress.current_file = None;
        progress.phase = ScannerPhase::Completed;
    }

    Ok((
        total_discovered,
        probed_count,
        skipped_count,
        quarantine_count,
    ))
}

/// Handler to trigger media library scan: `POST /api/v1/media/scan` (`FR-MED-001`, `FR-MED-005`).
pub async fn trigger_scan(
    State(state): State<AppState>,
    _admin: RequireAdmin,
    Json(payload): Json<ScanRequest>,
) -> Result<Response, ApiErrorResponse> {
    let (total_discovered, probed_count, skipped_count, quarantine_count) =
        run_media_scan(&state, payload.path.as_deref(), payload.force_rescan).await?;

    let res = json!({
        "status": "scan_initiated",
        "items_discovered": total_discovered,
        "items_probed": probed_count,
        "items_skipped": skipped_count,
        "items_quarantined": quarantine_count,
        "target_path": payload.path,
        "force_rescan": payload.force_rescan,
        "message": format!("Media indexing scan completed successfully. Discovered {total_discovered} files ({probed_count} probed, {skipped_count} skipped, {quarantine_count} quarantined).")
    });

    Ok((StatusCode::ACCEPTED, Json(res)).into_response())
}

/// Handler to retrieve scanner progress: `GET /api/v1/media/scan/status` (`FR-MED-001`, `FR-MED-005`).
pub async fn get_scan_status(
    State(state): State<AppState>,
    _session: AuthenticatedSession,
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
    state.persist_watch_progress(&record).await;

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
    state.persist_watch_progress(&record).await;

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
    state.delete_watch_progress(profile_id, &media_id).await;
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
    let items: Vec<_> = state
        .watch_history
        .get_continue_watching(profile_id, limit)
        .into_iter()
        .filter(|wp| {
            !state.root_acls.is_enforced()
                || can_read_media_id(&state, session.account_id(), session.role(), &wp.media_id)
        })
        .collect();

    Ok((StatusCode::OK, Json(items)).into_response())
}

/// Handler to retrieve "Next Up" episodic recommendations: `GET /api/v1/media/next-up` (`FR-MED-008`).
pub async fn next_up(
    State(state): State<AppState>,
    session: AuthenticatedSession,
) -> Result<Response, ApiErrorResponse> {
    let profile_id = session.profile_id().unwrap_or_else(|| session.account_id());

    let series_list: Vec<Series> = {
        let catalog = state
            .media_catalog
            .read()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
        catalog.all_series().into_iter().cloned().collect()
    };

    let mut next_up_list = Vec::new();

    for series in series_list {
        let Some(filtered_series) =
            filter_series_for_user(&state, session.account_id(), session.role(), series)
        else {
            continue;
        };
        if let Some(ep) = state
            .watch_history
            .compute_next_up_episode(profile_id, &filtered_series)
        {
            next_up_list.push(ep);
        }
    }

    Ok((StatusCode::OK, Json(next_up_list)).into_response())
}

/// Handler to list all watch history progress entries for the current profile: `GET /api/v1/media/watch-history`.
pub async fn list_watch_history(
    State(state): State<AppState>,
    session: AuthenticatedSession,
) -> Result<Response, ApiErrorResponse> {
    let profile_id = session.profile_id().unwrap_or_else(|| session.account_id());
    let records: Vec<_> = state
        .watch_history
        .get_profile_history(profile_id)
        .into_iter()
        .filter(|wp| {
            !state.root_acls.is_enforced()
                || can_read_media_id(&state, session.account_id(), session.role(), &wp.media_id)
        })
        .collect();
    Ok((StatusCode::OK, Json(records)).into_response())
}

fn infer_photo_mime(path: &FsPath) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        Some("avif") => "image/avif",
        Some("bmp") => "image/bmp",
        Some("svg") => "image/svg+xml",
        _ => "image/jpeg",
    }
}

/// Query parameters for resized photo thumbnail requests (`Subphase 4.1.1`).
#[derive(Debug, Clone, Deserialize, Default)]
pub struct PhotoThumbnailQuery {
    /// Optional short-lived or bearer stream token.
    pub token: Option<String>,
    /// Target thumbnail width in pixels (`320` or `1080`, defaults to `320`).
    pub size: Option<u32>,
}

/// Optional CDN offload flag (`?cdn=true`) for thumbnails and artwork (`Subphase 2.2.1`).
#[derive(Debug, Clone, Deserialize, Default)]
pub struct R2CdnQuery {
    /// When `true` and the asset has been mirrored to Cloudflare R2, returns a `307` redirect.
    pub cdn: Option<bool>,
}

/// Chronological day/month grouping bucket in [`PhotoTimelineResponse`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhotoTimelineBucket {
    /// Day bucket key formatted as `YYYY-MM-DD`.
    pub key: String,
    /// Calendar year of this bucket.
    pub year: u16,
    /// Calendar month (`1..=12`).
    pub month: u8,
    /// Calendar day (`1..=31`).
    pub day: u8,
    /// Display day label (`YYYY-MM-DD`).
    pub label: String,
    /// Month scrubber key (`YYYY-MM`).
    pub month_key: String,
    /// Number of photos in this bucket.
    pub count: usize,
    /// Zero-based start index within [`PhotoTimelineResponse::photos`].
    pub start_index: usize,
}

/// Response payload for `GET /api/v1/media/photos/timeline`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhotoTimelineResponse {
    /// Total ACL-visible photos.
    pub total: usize,
    /// Count of photos containing GPS coordinates.
    pub gps_count: usize,
    /// Reverse-chronological day buckets with month scrubber metadata.
    pub buckets: Vec<PhotoTimelineBucket>,
    /// Sorted photos matching the bucket `start_index` ranges.
    pub photos: Vec<Photo>,
}

/// Geotagged photo pin returned by `GET /api/v1/media/photos/map`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhotoMapPin {
    /// Photo identifier.
    pub id: String,
    /// Photo display title.
    pub title: String,
    /// Capture timestamp in ISO-8601 format if known.
    pub date_taken: Option<String>,
    /// Latitude in decimal degrees.
    pub lat: f64,
    /// Longitude in decimal degrees.
    pub lon: f64,
    /// Altitude in meters above sea level if available.
    pub altitude_m: Option<f32>,
    /// Camera manufacturer from EXIF.
    pub camera_make: Option<String>,
    /// Camera model from EXIF.
    pub camera_model: Option<String>,
    /// Photo width in pixels.
    pub width: u32,
    /// Photo height in pixels.
    pub height: u32,
}

/// Response payload for `GET /api/v1/media/photos/map`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhotoMapResponse {
    /// Total ACL-visible geotagged photos.
    pub total_geotagged: usize,
    /// Geotagged pins ready for interactive clustering/rendering.
    pub pins: Vec<PhotoMapPin>,
}

fn normalize_photo_timestamp_sort_key(date_taken: Option<&str>) -> String {
    let raw = date_taken.unwrap_or("").trim();
    if raw.len() >= 10 {
        let mut out = String::with_capacity(20);
        for (idx, ch) in raw.chars().take(19).enumerate() {
            if (idx == 4 || idx == 7) && ch == ':' {
                out.push('-');
            } else if idx == 10 && (ch == ' ' || ch == 'T') {
                out.push('T');
            } else {
                out.push(ch);
            }
        }
        if out.len() >= 10 {
            return out;
        }
    }
    "1970-01-01T00:00:00".to_string()
}

fn parse_day_ymd(sort_key: &str) -> (u16, u8, u8, String) {
    let date_part = &sort_key[..10.min(sort_key.len())];
    let mut parts = date_part.split('-');
    let year = parts
        .next()
        .and_then(|s| s.parse::<u16>().ok())
        .filter(|y| *y >= 1900)
        .unwrap_or(1970);
    let month = parts
        .next()
        .and_then(|s| s.parse::<u8>().ok())
        .filter(|m| (1..=12).contains(m))
        .unwrap_or(1);
    let day = parts
        .next()
        .and_then(|s| s.parse::<u8>().ok())
        .filter(|d| (1..=31).contains(d))
        .unwrap_or(1);
    (year, month, day, format!("{year:04}-{month:02}-{day:02}"))
}

/// Returns photos grouped in reverse-chronological order with timeline scrubber buckets:
/// `GET /api/v1/media/photos/timeline`.
pub async fn get_photo_timeline(
    State(state): State<AppState>,
    session: AuthenticatedSession,
) -> Result<Response, ApiErrorResponse> {
    let mut photos: Vec<Photo> = {
        let catalog = state
            .media_catalog
            .read()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
        catalog.all_photos().into_iter().cloned().collect()
    };
    if let Ok(proj) = state.federated_catalog.read() {
        for fed_photos in proj.photos_by_node.values() {
            photos.extend(fed_photos.iter().cloned());
        }
    }

    photos.retain(|p| can_read_file_path(&state, session.account_id(), session.role(), &p.file_id));

    photos.sort_by(|a, b| {
        let ka = normalize_photo_timestamp_sort_key(a.date_taken.as_deref());
        let kb = normalize_photo_timestamp_sort_key(b.date_taken.as_deref());
        kb.cmp(&ka).then_with(|| a.id.cmp(&b.id))
    });

    let gps_count = photos
        .iter()
        .filter(|p| p.has_gps && p.gps_latitude.is_some() && p.gps_longitude.is_some())
        .count();

    let mut buckets: Vec<PhotoTimelineBucket> = Vec::new();
    for (idx, photo) in photos.iter().enumerate() {
        let sort_key = normalize_photo_timestamp_sort_key(photo.date_taken.as_deref());
        let (year, month, day, day_key) = parse_day_ymd(&sort_key);
        if let Some(last) = buckets.last_mut() {
            if last.key == day_key {
                last.count += 1;
                continue;
            }
        }
        buckets.push(PhotoTimelineBucket {
            key: day_key.clone(),
            year,
            month,
            day,
            label: day_key,
            month_key: format!("{year:04}-{month:02}"),
            count: 1,
            start_index: idx,
        });
    }

    Ok((
        StatusCode::OK,
        Json(PhotoTimelineResponse {
            total: photos.len(),
            gps_count,
            buckets,
            photos,
        }),
    )
        .into_response())
}

/// Returns ACL-filtered geotagged photos for interactive map rendering:
/// `GET /api/v1/media/photos/map`.
pub async fn get_photo_map(
    State(state): State<AppState>,
    session: AuthenticatedSession,
) -> Result<Response, ApiErrorResponse> {
    let mut photos: Vec<Photo> = {
        let catalog = state
            .media_catalog
            .read()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
        catalog.all_photos().into_iter().cloned().collect()
    };
    if let Ok(proj) = state.federated_catalog.read() {
        for fed_photos in proj.photos_by_node.values() {
            photos.extend(fed_photos.iter().cloned());
        }
    }

    photos.retain(|p| can_read_file_path(&state, session.account_id(), session.role(), &p.file_id));

    photos.sort_by(|a, b| {
        let ka = normalize_photo_timestamp_sort_key(a.date_taken.as_deref());
        let kb = normalize_photo_timestamp_sort_key(b.date_taken.as_deref());
        kb.cmp(&ka).then_with(|| a.id.cmp(&b.id))
    });

    let pins: Vec<PhotoMapPin> = photos
        .into_iter()
        .filter_map(|p| match (p.gps_latitude, p.gps_longitude) {
            (Some(lat), Some(lon)) if lat.is_finite() && lon.is_finite() => Some(PhotoMapPin {
                id: p.id,
                title: p.title,
                date_taken: p.date_taken,
                lat,
                lon,
                altitude_m: p.gps_altitude_m,
                camera_make: p.camera_make,
                camera_model: p.camera_model,
                width: p.width,
                height: p.height,
            }),
            _ => None,
        })
        .collect();

    Ok((
        StatusCode::OK,
        Json(PhotoMapResponse {
            total_geotagged: pins.len(),
            pins,
        }),
    )
        .into_response())
}

async fn transcode_photo_webp_thumbnail(
    source_path: &str,
    width_px: u32,
    dest_path: &FsPath,
) -> bool {
    let tmp_path = dest_path.with_extension("tmp.webp");
    let vf = format!("scale='min({width_px},iw)':-2:force_original_aspect_ratio=decrease");
    let mut cmd = tokio::process::Command::new("ffmpeg");
    cmd.arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-y")
        .arg("-i")
        .arg(source_path)
        .arg("-vf")
        .arg(&vf)
        .arg("-c:v")
        .arg("libwebp")
        .arg("-q:v")
        .arg("80")
        .arg("-frames:v")
        .arg("1")
        .arg(&tmp_path)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true);

    let Ok(Ok(status)) =
        tokio::time::timeout(std::time::Duration::from_secs(8), cmd.status()).await
    else {
        let _ = tokio::fs::remove_file(&tmp_path).await;
        return false;
    };

    if status.success()
        && tokio::fs::metadata(&tmp_path)
            .await
            .is_ok_and(|m| m.len() > 24)
        && tokio::fs::rename(&tmp_path, dest_path).await.is_ok()
    {
        return true;
    }
    let _ = tokio::fs::remove_file(&tmp_path).await;
    false
}

async fn serve_photo_thumbnail_response(
    state: &AppState,
    photo_id: &str,
    file_path: &str,
    requested_size: u32,
) -> Result<Response, ApiErrorResponse> {
    serve_photo_thumbnail_response_with_cdn(state, photo_id, file_path, requested_size, false).await
}

async fn serve_photo_thumbnail_response_with_cdn(
    state: &AppState,
    photo_id: &str,
    file_path: &str,
    requested_size: u32,
    cdn_redirect: bool,
) -> Result<Response, ApiErrorResponse> {
    let bucket_size = if requested_size >= 720 { 1080 } else { 320 };
    let r2_asset = R2AssetKind::PhotoThumb {
        photo_id: photo_id.to_string(),
        size_px: bucket_size,
    };
    if let Some(redirect) = try_r2_cdn_redirect(R2AssetMirror::global(), &r2_asset, cdn_redirect) {
        return Ok(redirect);
    }

    let thumbs_dir = state.artwork_dir().join("thumbs");
    tokio::fs::create_dir_all(&thumbs_dir)
        .await
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;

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
    let webp_path = thumbs_dir.join(format!("{safe_id}_{bucket_size}.webp"));

    let src_mtime = tokio::fs::metadata(file_path)
        .await
        .map_err(|_| ApiErrorResponse::not_found(format!("Photo '{photo_id}' file missing")))?
        .modified()
        .ok();

    let cache_is_fresh = tokio::fs::metadata(&webp_path)
        .await
        .ok()
        .filter(|m| m.len() > 24)
        .is_some_and(|m| match (src_mtime, m.modified().ok()) {
            (Some(s), Some(c)) => c >= s,
            _ => true,
        });

    if cache_is_fresh {
        if let Ok(bytes) = tokio::fs::read(&webp_path).await {
            if !bytes.is_empty() {
                return Ok(build_cached_asset_response_with_r2(
                    r2_asset,
                    bytes,
                    "image/webp",
                    Some("HIT"),
                    cdn_redirect,
                ));
            }
        }
    }

    static PHOTO_THUMB_SEM: tokio::sync::OnceCell<Arc<Semaphore>> =
        tokio::sync::OnceCell::const_new();
    let sem = PHOTO_THUMB_SEM
        .get_or_init(|| async { Arc::new(Semaphore::new(4)) })
        .await;
    let _permit = sem
        .acquire()
        .await
        .map_err(|_| ApiErrorResponse::internal_error("Photo thumbnail semaphore closed"))?;

    if tokio::fs::metadata(&webp_path)
        .await
        .is_ok_and(|m| m.len() > 24)
    {
        if let Ok(bytes) = tokio::fs::read(&webp_path).await {
            if !bytes.is_empty() {
                return Ok(build_cached_asset_response_with_r2(
                    r2_asset,
                    bytes,
                    "image/webp",
                    Some("HIT"),
                    cdn_redirect,
                ));
            }
        }
    }

    if transcode_photo_webp_thumbnail(file_path, bucket_size, &webp_path).await {
        if let Ok(bytes) = tokio::fs::read(&webp_path).await {
            return Ok(build_cached_asset_response_with_r2(
                r2_asset,
                bytes,
                "image/webp",
                Some("MISS"),
                cdn_redirect,
            ));
        }
    }

    // Graceful fallback when running against synthetic tiny test fixtures or non-WebP decoders.
    let raw = tokio::fs::read(file_path).await.map_err(|_| {
        ApiErrorResponse::not_found(format!("Photo thumbnail for '{photo_id}' unavailable"))
    })?;
    let mime = infer_photo_mime(FsPath::new(file_path));
    Ok(build_cached_asset_response_with_r2(
        r2_asset,
        raw,
        mime,
        Some("RAW-FALLBACK"),
        cdn_redirect,
    ))
}

/// Internal photo thumbnail export for verified federation Hubs (`Subphase 5.2.1`).
pub(crate) async fn get_photo_thumbnail_federated(
    state: &AppState,
    photo_id: &str,
    size: u32,
    hub: &crate::routes::federation_proxy::VerifiedFederatedHub,
) -> Result<Response, ApiErrorResponse> {
    let file_path = {
        let catalog = state
            .media_catalog
            .read()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
        catalog
            .all_photos()
            .into_iter()
            .find(|p| p.id == photo_id)
            .map(|p| p.file_id.clone())
            .ok_or_else(|| ApiErrorResponse::not_found(format!("Photo '{photo_id}' not found")))?
    };
    if !hub.allowed_root_ids.iter().any(|r| r == "*") {
        let root_id = crate::middleware::acl::resolve_root_id_for_path(state, &file_path)
            .ok_or_else(|| ApiErrorResponse::forbidden("FEDERATION_ROOT_DENIED", "Root denied"))?;
        if !hub.allows_root(&root_id) {
            return Err(ApiErrorResponse::forbidden(
                "FEDERATION_ROOT_DENIED",
                "Root is not shared with this Primary Hub",
            ));
        }
    }
    serve_photo_thumbnail_response(state, photo_id, &file_path, size).await
}

/// Serves a cached 320px/1080px WebP thumbnail pyramid for a personal photo:
/// `GET /api/v1/media/photos/{photo_id}/thumbnail?size=320|1080`.
pub async fn get_photo_thumbnail(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<PhotoThumbnailQuery>,
    Query(cdn_q): Query<R2CdnQuery>,
    Path(photo_id): Path<String>,
) -> Result<Response, ApiErrorResponse> {
    let claims = authenticate_stream_request(&state, &headers, query.token.as_deref())?;
    if crate::routes::federation::is_federated_media_id(&photo_id) {
        if state.root_acls.is_enforced()
            && !can_read_media_id(&state, &claims.account_id, claims.role, &photo_id)
        {
            return Err(ApiErrorResponse::forbidden(
                "MEDIA_ACL_DENIED",
                format!("You do not have permission to access photo '{photo_id}'"),
            ));
        }
        return crate::routes::federation::proxy_federated_photo_thumbnail(
            &state,
            &photo_id,
            query.size.unwrap_or(320),
            &headers,
        )
        .await;
    }
    let file_path = {
        let catalog = state
            .media_catalog
            .read()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
        catalog
            .all_photos()
            .into_iter()
            .find(|p| p.id == photo_id)
            .map(|p| p.file_id.clone())
            .ok_or_else(|| ApiErrorResponse::not_found(format!("Photo '{photo_id}' not found")))?
    };

    if !can_read_file_path(&state, &claims.account_id, claims.role, &file_path) {
        return Err(ApiErrorResponse::forbidden(
            "MEDIA_ACL_DENIED",
            format!("You do not have permission to access photo '{photo_id}'"),
        ));
    }

    serve_photo_thumbnail_response_with_cdn(
        &state,
        &photo_id,
        &file_path,
        query.size.unwrap_or(320),
        cdn_q.cdn.unwrap_or(false),
    )
    .await
}

/// Internal photo file export for verified federation Hubs (`Subphase 5.2.1`).
pub(crate) async fn get_photo_file_federated(
    state: &AppState,
    photo_id: &str,
    hub: &crate::routes::federation_proxy::VerifiedFederatedHub,
) -> Result<Response, ApiErrorResponse> {
    let file_path = {
        let catalog = state
            .media_catalog
            .read()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
        catalog
            .all_photos()
            .into_iter()
            .find(|p| p.id == photo_id)
            .map(|p| p.file_id.clone())
            .ok_or_else(|| ApiErrorResponse::not_found(format!("Photo '{photo_id}' not found")))?
    };
    if !hub.allowed_root_ids.iter().any(|r| r == "*") {
        let root_id = crate::middleware::acl::resolve_root_id_for_path(state, &file_path)
            .ok_or_else(|| ApiErrorResponse::forbidden("FEDERATION_ROOT_DENIED", "Root denied"))?;
        if !hub.allows_root(&root_id) {
            return Err(ApiErrorResponse::forbidden(
                "FEDERATION_ROOT_DENIED",
                "Root is not shared with this Primary Hub",
            ));
        }
    }
    let bytes = tokio::fs::read(&file_path).await.map_err(|_| {
        ApiErrorResponse::not_found(format!("Photo file for '{photo_id}' is unavailable"))
    })?;
    let mime = infer_photo_mime(FsPath::new(&file_path));
    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, mime),
            (header::CACHE_CONTROL, "private, max-age=3600"),
        ],
        Body::from(bytes),
    )
        .into_response())
}

/// Streams a scanned personal photo safely with MIME inference: `GET /api/v1/media/photos/{photo_id}/file`.
pub async fn get_photo_file(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<StreamAuthQuery>,
    Path(photo_id): Path<String>,
) -> Result<Response, ApiErrorResponse> {
    let claims = authenticate_stream_request(&state, &headers, query.token.as_deref())?;
    if crate::routes::federation::is_federated_media_id(&photo_id) {
        if state.root_acls.is_enforced()
            && !can_read_media_id(&state, &claims.account_id, claims.role, &photo_id)
        {
            return Err(ApiErrorResponse::forbidden(
                "MEDIA_ACL_DENIED",
                format!("You do not have permission to access photo '{photo_id}'"),
            ));
        }
        return crate::routes::federation::proxy_federated_photo_file(&state, &photo_id, &headers)
            .await;
    }

    let file_path = {
        let catalog = state
            .media_catalog
            .read()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;

        catalog
            .all_photos()
            .into_iter()
            .find(|p| p.id == photo_id)
            .map(|p| p.file_id.clone())
            .ok_or_else(|| ApiErrorResponse::not_found(format!("Photo '{photo_id}' not found")))?
    };

    if !can_read_file_path(&state, &claims.account_id, claims.role, &file_path) {
        return Err(ApiErrorResponse::forbidden(
            "MEDIA_ACL_DENIED",
            format!("You do not have permission to access photo '{photo_id}'"),
        ));
    }

    let bytes = tokio::fs::read(&file_path).await.map_err(|_| {
        ApiErrorResponse::not_found(format!("Photo file for '{photo_id}' is unavailable"))
    })?;

    let mime = infer_photo_mime(FsPath::new(&file_path));
    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, mime),
            (header::CACHE_CONTROL, "private, max-age=3600"),
        ],
        Body::from(bytes),
    )
        .into_response())
}

fn resolve_thumbnail_source(catalog: &MediaCatalog, media_id: &str) -> Option<(String, u32, bool)> {
    if let Some(movie) = catalog.get_movie(media_id) {
        if let Some(v) = movie.versions.first() {
            return Some((v.file_id.clone(), movie.duration_secs, false));
        }
    }
    for series in catalog.all_series() {
        if series.id == media_id {
            if let Some(ep) = series.seasons.first().and_then(|s| s.episodes.first()) {
                if let Some(v) = ep.versions.first() {
                    return Some((v.file_id.clone(), ep.duration_secs, false));
                }
            }
        }
        for season in &series.seasons {
            for ep in &season.episodes {
                if ep.id == media_id {
                    if let Some(v) = ep.versions.first() {
                        return Some((v.file_id.clone(), ep.duration_secs, false));
                    }
                }
            }
        }
    }
    if let Some(photo) = catalog.all_photos().into_iter().find(|p| p.id == media_id) {
        return Some((photo.file_id.clone(), 0, true));
    }
    None
}

async fn extract_video_frame_jpeg(source_path: &str, seek_secs: f64, dest_path: &FsPath) -> bool {
    let tmp_path = dest_path.with_extension("tmp.jpg");
    let mut cmd = tokio::process::Command::new("ffmpeg");
    cmd.arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-y")
        .arg("-ss")
        .arg(format!("{seek_secs:.2}"))
        .arg("-i")
        .arg(source_path)
        .arg("-frames:v")
        .arg("1")
        .arg("-vf")
        .arg("scale=480:-2")
        .arg("-q:v")
        .arg("4")
        .arg(&tmp_path)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true);

    let Ok(Ok(status)) =
        tokio::time::timeout(std::time::Duration::from_secs(6), cmd.status()).await
    else {
        let _ = tokio::fs::remove_file(&tmp_path).await;
        return false;
    };

    if status.success()
        && tokio::fs::metadata(&tmp_path)
            .await
            .is_ok_and(|m| m.len() > 256)
        && tokio::fs::rename(&tmp_path, dest_path).await.is_ok()
    {
        return true;
    }
    let _ = tokio::fs::remove_file(&tmp_path).await;
    false
}

/// Returns a cached or FFmpeg-extracted JPEG thumbnail for any movie, series, episode, or photo:
/// `GET /api/v1/media/items/{media_id}/thumbnail`.
pub(crate) async fn get_media_thumbnail_federated(
    state: &AppState,
    media_id: &str,
    hub: &crate::routes::federation_proxy::VerifiedFederatedHub,
) -> Result<Response, ApiErrorResponse> {
    let (source_path, duration_secs, is_photo) = {
        let catalog = state
            .media_catalog
            .read()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
        resolve_thumbnail_source(&catalog, media_id)
            .ok_or_else(|| ApiErrorResponse::not_found(format!("Media '{media_id}' not found")))?
    };
    if !hub.allowed_root_ids.iter().any(|r| r == "*") {
        let root_id = crate::middleware::acl::resolve_root_id_for_path(state, &source_path)
            .ok_or_else(|| ApiErrorResponse::forbidden("FEDERATION_ROOT_DENIED", "Root denied"))?;
        if !hub.allows_root(&root_id) {
            return Err(ApiErrorResponse::forbidden(
                "FEDERATION_ROOT_DENIED",
                "Root is not shared with this Primary Hub",
            ));
        }
    }
    serve_media_thumbnail_inner(state, media_id, &source_path, duration_secs, is_photo).await
}

/// Serves cached artwork or extracts a poster frame JPEG for a movie, series, or episode.
pub async fn get_media_thumbnail(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<StreamAuthQuery>,
    Query(cdn_q): Query<R2CdnQuery>,
    Path(media_id): Path<String>,
) -> Result<Response, ApiErrorResponse> {
    let claims = authenticate_stream_request(&state, &headers, query.token.as_deref())?;
    if crate::routes::federation::is_federated_media_id(&media_id) {
        if state.root_acls.is_enforced()
            && !can_read_media_id(&state, &claims.account_id, claims.role, &media_id)
        {
            return Err(ApiErrorResponse::forbidden(
                "MEDIA_ACL_DENIED",
                format!("You do not have permission to access thumbnail for '{media_id}'"),
            ));
        }
        return crate::routes::federation::proxy_federated_media_thumbnail(
            &state, &media_id, &headers,
        )
        .await;
    }

    let (source_path, duration_secs, is_photo) = {
        let catalog = state
            .media_catalog
            .read()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
        resolve_thumbnail_source(&catalog, &media_id)
            .ok_or_else(|| ApiErrorResponse::not_found(format!("Media '{media_id}' not found")))?
    };

    if !can_read_file_path(&state, &claims.account_id, claims.role, &source_path) {
        return Err(ApiErrorResponse::forbidden(
            "MEDIA_ACL_DENIED",
            format!("You do not have permission to access thumbnail for '{media_id}'"),
        ));
    }

    serve_media_thumbnail_inner_with_cdn(
        &state,
        &media_id,
        &source_path,
        duration_secs,
        is_photo,
        cdn_q.cdn.unwrap_or(false),
    )
    .await
}

async fn serve_media_thumbnail_inner(
    state: &AppState,
    media_id: &str,
    source_path: &str,
    duration_secs: u32,
    is_photo: bool,
) -> Result<Response, ApiErrorResponse> {
    serve_media_thumbnail_inner_with_cdn(
        state,
        media_id,
        source_path,
        duration_secs,
        is_photo,
        false,
    )
    .await
}

async fn serve_media_thumbnail_inner_with_cdn(
    state: &AppState,
    media_id: &str,
    source_path: &str,
    duration_secs: u32,
    is_photo: bool,
    cdn_redirect: bool,
) -> Result<Response, ApiErrorResponse> {
    if is_photo {
        return serve_photo_thumbnail_response_with_cdn(
            state,
            media_id,
            source_path,
            320,
            cdn_redirect,
        )
        .await;
    }

    let r2_media_thumb = R2AssetKind::MediaThumb {
        media_id: media_id.to_string(),
    };
    if let Some(redirect) =
        try_r2_cdn_redirect(R2AssetMirror::global(), &r2_media_thumb, cdn_redirect)
    {
        return Ok(redirect);
    }

    let poster_hint: Option<String> = state.media_catalog.read().ok().and_then(|c| {
        if let Some(m) = c.get_movie(media_id) {
            return m.poster_path.clone();
        }
        if let Some(s) = c.get_series(media_id) {
            return s.poster_path.clone();
        }
        for s in c.all_series() {
            if s.seasons
                .iter()
                .any(|sec| sec.episodes.iter().any(|e| e.id == media_id))
            {
                return s.poster_path.clone();
            }
        }
        None
    });
    if let Some((art_bytes, art_mime)) = read_cached_or_local_artwork(
        &state.artwork_dir(),
        media_id,
        "poster",
        poster_hint.as_deref(),
    )
    .await
    {
        let r2_poster = R2AssetKind::Poster {
            media_id: media_id.to_string(),
            kind: "poster".to_string(),
            ext: extension_for_mime(art_mime).to_string(),
        };
        return Ok(build_cached_asset_response_with_r2(
            r2_poster,
            art_bytes,
            art_mime,
            None,
            cdn_redirect,
        ));
    }

    let safe_id: String = media_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let thumb_dir = state.scratch_manager.scratch_root().join("thumbnails");
    let _ = tokio::fs::create_dir_all(&thumb_dir).await;
    let thumb_path = thumb_dir.join(format!("{safe_id}.jpg"));

    if let Ok(bytes) = tokio::fs::read(&thumb_path).await {
        if bytes.len() > 256 {
            return Ok(build_cached_asset_response_with_r2(
                r2_media_thumb,
                bytes,
                "image/jpeg",
                None,
                cdn_redirect,
            ));
        }
    }

    static THUMB_SEM: tokio::sync::OnceCell<Arc<Semaphore>> = tokio::sync::OnceCell::const_new();
    let sem = THUMB_SEM
        .get_or_init(|| async { Arc::new(Semaphore::new(4)) })
        .await;
    let _permit = sem
        .acquire()
        .await
        .map_err(|_| ApiErrorResponse::internal_error("Thumbnail extractor semaphore closed"))?;

    if let Ok(bytes) = tokio::fs::read(&thumb_path).await {
        if bytes.len() > 256 {
            return Ok(build_cached_asset_response_with_r2(
                r2_media_thumb,
                bytes,
                "image/jpeg",
                None,
                cdn_redirect,
            ));
        }
    }

    let target_seek = if duration_secs > 20 {
        (f64::from(duration_secs) * 0.12).clamp(12.0, 90.0)
    } else if duration_secs > 3 {
        f64::from(duration_secs) * 0.3
    } else {
        0.5
    };

    let extracted = extract_video_frame_jpeg(source_path, target_seek, &thumb_path).await
        || extract_video_frame_jpeg(source_path, 0.5, &thumb_path).await;

    if extracted {
        if let Ok(bytes) = tokio::fs::read(&thumb_path).await {
            return Ok(build_cached_asset_response_with_r2(
                r2_media_thumb,
                bytes,
                "image/jpeg",
                None,
                cdn_redirect,
            ));
        }
    }

    Err(ApiErrorResponse::not_found(format!(
        "Thumbnail unavailable for '{media_id}'"
    )))
}

/// Persisted favorite media entry returned by favorites endpoints (`Subphase 1.1.2`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FavoriteEntry {
    /// Favorited media item ID.
    pub media_id: String,
    /// Timestamp when favorited.
    pub added_at: String,
}

/// Lists all favorited media IDs for the authenticated profile: `GET /api/v1/media/favorites`.
pub async fn list_favorites(
    State(state): State<AppState>,
    session: AuthenticatedSession,
) -> Result<Response, ApiErrorResponse> {
    let profile_id = session.profile_id().unwrap_or_else(|| session.account_id());
    let raw_items: Vec<FavoriteEntry> = state
        .favorites
        .read()
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?
        .iter()
        .filter(|((pid, _), _)| pid == profile_id)
        .map(|((_, mid), added_at)| FavoriteEntry {
            media_id: mid.clone(),
            added_at: added_at.clone(),
        })
        .collect();
    let mut items: Vec<FavoriteEntry> = raw_items
        .into_iter()
        .filter(|f| {
            !state.root_acls.is_enforced()
                || can_read_media_id(&state, session.account_id(), session.role(), &f.media_id)
        })
        .collect();
    items.sort_by(|a, b| b.added_at.cmp(&a.added_at));
    Ok((StatusCode::OK, Json(items)).into_response())
}

/// Adds a media item to the authenticated profile's favorites: `POST /api/v1/media/favorites/:media_id`.
pub async fn add_favorite(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(media_id): Path<String>,
) -> Result<Response, ApiErrorResponse> {
    if state.root_acls.is_enforced()
        && !can_read_media_id(&state, session.account_id(), session.role(), &media_id)
    {
        return Err(ApiErrorResponse::forbidden(
            "MEDIA_ACL_DENIED",
            format!("You do not have permission to favorite '{media_id}'"),
        ));
    }
    let profile_id = session.profile_id().unwrap_or_else(|| session.account_id());
    let added_at = now_rfc3339();
    {
        let mut favs = state
            .favorites
            .write()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
        favs.insert((profile_id.to_string(), media_id.clone()), added_at.clone());
    }
    state
        .persist_favorite_add(profile_id, &media_id, &added_at)
        .await;
    Ok((
        StatusCode::OK,
        Json(json!({
            "media_id": media_id,
            "is_favorite": true,
            "added_at": added_at
        })),
    )
        .into_response())
}

/// Removes a media item from the authenticated profile's favorites: `DELETE /api/v1/media/favorites/:media_id`.
pub async fn remove_favorite(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(media_id): Path<String>,
) -> Result<Response, ApiErrorResponse> {
    let profile_id = session.profile_id().unwrap_or_else(|| session.account_id());
    let removed = state
        .favorites
        .write()
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?
        .remove(&(profile_id.to_string(), media_id.clone()))
        .is_some();
    state.persist_favorite_remove(profile_id, &media_id).await;
    Ok((
        StatusCode::OK,
        Json(json!({
            "media_id": media_id,
            "is_favorite": false,
            "removed": removed
        })),
    )
        .into_response())
}

/// Request payload to attach a custom user tag to a media entity.
#[derive(Debug, Clone, Deserialize)]
pub struct AddTagRequest {
    /// Custom user tag name (normalized to lowercase, `1..=32` chars).
    pub tag: String,
}

/// Internal artwork export for verified federation Hubs (`Subphase 5.2.1`).
pub(crate) async fn get_media_artwork_federated(
    state: &AppState,
    media_id: &str,
    kind: &str,
    hub: &crate::routes::federation_proxy::VerifiedFederatedHub,
) -> Result<Response, ApiErrorResponse> {
    let want_backdrop = kind.eq_ignore_ascii_case("backdrop");
    let kind_norm = if want_backdrop { "backdrop" } else { "poster" };
    let (hint_path, backing_source) = {
        let catalog = state
            .media_catalog
            .read()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
        if let Some(m) = catalog.get_movie(media_id) {
            (
                if want_backdrop {
                    m.backdrop_path.clone()
                } else {
                    m.poster_path.clone()
                },
                Some(m.file_id.clone()),
            )
        } else if let Some(s) = catalog.get_series(media_id) {
            let backing = s
                .seasons
                .first()
                .and_then(|sec| sec.episodes.first())
                .and_then(|e| e.versions.first().map(|v| v.file_id.clone()));
            (
                if want_backdrop {
                    s.backdrop_path.clone()
                } else {
                    s.poster_path.clone()
                },
                backing,
            )
        } else {
            return Err(ApiErrorResponse::not_found(format!(
                "Media '{media_id}' not found"
            )));
        }
    };
    if let Some(ref src) = backing_source {
        if !hub.allowed_root_ids.iter().any(|r| r == "*") {
            let root_id =
                crate::middleware::acl::resolve_root_id_for_path(state, src).ok_or_else(|| {
                    ApiErrorResponse::forbidden("FEDERATION_ROOT_DENIED", "Root denied")
                })?;
            if !hub.allows_root(&root_id) {
                return Err(ApiErrorResponse::forbidden(
                    "FEDERATION_ROOT_DENIED",
                    "Root is not shared with this Primary Hub",
                ));
            }
        }
    }
    if let Some((bytes, mime)) = read_cached_or_local_artwork(
        &state.artwork_dir(),
        media_id,
        kind_norm,
        hint_path.as_deref(),
    )
    .await
    {
        return Ok((
            StatusCode::OK,
            [
                (header::CONTENT_TYPE, mime),
                (header::CACHE_CONTROL, "private, max-age=86400"),
            ],
            Body::from(bytes),
        )
            .into_response());
    }
    Err(ApiErrorResponse::not_found(format!(
        "No {kind_norm} artwork cached for '{media_id}'"
    )))
}

/// Serves locally cached or sidecar poster/backdrop artwork:
/// `GET /api/v1/media/items/{media_id}/artwork/{kind}` (`kind` = `poster` | `backdrop`).
pub async fn get_media_artwork(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<StreamAuthQuery>,
    Query(cdn_q): Query<R2CdnQuery>,
    Path((media_id, kind)): Path<(String, String)>,
) -> Result<Response, ApiErrorResponse> {
    let claims = authenticate_stream_request(&state, &headers, query.token.as_deref())?;
    let want_backdrop = kind.eq_ignore_ascii_case("backdrop");
    let kind_norm = if want_backdrop { "backdrop" } else { "poster" };
    let cdn_redirect = cdn_q.cdn.unwrap_or(false);

    if state.root_acls.is_enforced()
        && !can_read_media_id(&state, &claims.account_id, claims.role, &media_id)
    {
        return Err(ApiErrorResponse::forbidden(
            "MEDIA_ACL_DENIED",
            format!("You do not have permission to access artwork for '{media_id}'"),
        ));
    }

    if crate::routes::federation::is_federated_media_id(&media_id) {
        return crate::routes::federation::proxy_federated_artwork(
            &state, &media_id, kind_norm, &headers,
        )
        .await;
    }

    let (hint_path, backing_source) = {
        let catalog = state
            .media_catalog
            .read()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
        if let Some(m) = catalog.get_movie(&media_id) {
            (
                if want_backdrop {
                    m.backdrop_path.clone()
                } else {
                    m.poster_path.clone()
                },
                Some(m.file_id.clone()),
            )
        } else if let Some(s) = catalog.get_series(&media_id) {
            let backing = s
                .seasons
                .first()
                .and_then(|sec| sec.episodes.first())
                .and_then(|e| e.versions.first().map(|v| v.file_id.clone()));
            (
                if want_backdrop {
                    s.backdrop_path.clone()
                } else {
                    s.poster_path.clone()
                },
                backing,
            )
        } else {
            return Err(ApiErrorResponse::not_found(format!(
                "Media '{media_id}' not found"
            )));
        }
    };

    if let Some(src) = backing_source {
        if !can_read_file_path(&state, &claims.account_id, claims.role, &src) {
            return Err(ApiErrorResponse::forbidden(
                "MEDIA_ACL_DENIED",
                format!("You do not have permission to access artwork for '{media_id}'"),
            ));
        }
    }

    if let Some((bytes, mime)) = read_cached_or_local_artwork(
        &state.artwork_dir(),
        &media_id,
        kind_norm,
        hint_path.as_deref(),
    )
    .await
    {
        let r2_asset = R2AssetKind::Poster {
            media_id: media_id.clone(),
            kind: kind_norm.to_string(),
            ext: extension_for_mime(mime).to_string(),
        };
        return Ok(build_cached_asset_response_with_r2(
            r2_asset,
            bytes,
            mime,
            None,
            cdn_redirect,
        ));
    }

    Err(ApiErrorResponse::not_found(format!(
        "No {kind_norm} artwork cached for '{media_id}'"
    )))
}

/// Triggers on-demand opt-in TMDb enrichment (`UMH_TMDB_API_KEY`) for a movie or series (`RequireAdmin`).
pub async fn enrich_media_item(
    State(state): State<AppState>,
    _admin: RequireAdmin,
    Path(media_id): Path<String>,
) -> Result<Response, ApiErrorResponse> {
    if tmdb_api_key().is_none() {
        return Ok((
            StatusCode::OK,
            Json(json!({
                "media_id": media_id,
                "enriched": false,
                "offline_only": true,
                "message": "UMH_TMDB_API_KEY is unset; operating strictly offline with local NFO & sidecar assets."
            })),
        )
            .into_response());
    }

    let (maybe_movie, maybe_series) = {
        let catalog = state
            .media_catalog
            .read()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
        (
            catalog.get_movie(&media_id).cloned(),
            catalog.get_series(&media_id).cloned(),
        )
    };

    if let Some(mut m) = maybe_movie {
        let enriched = enrich_movie_from_tmdb(&state, &mut m).await;
        if enriched {
            if let Ok(mut catalog) = state.media_catalog.write() {
                catalog.insert_movie(m.clone());
            }
            state.persist_catalog_snapshot_and_mtimes().await;
        }
        return Ok((
            StatusCode::OK,
            Json(json!({
                "media_id": media_id,
                "enriched": enriched,
                "offline_only": false,
                "has_poster": m.poster_path.is_some(),
                "has_backdrop": m.backdrop_path.is_some(),
            })),
        )
            .into_response());
    }

    if let Some(mut s) = maybe_series {
        let enriched = enrich_series_from_tmdb(&state, &mut s).await;
        if enriched {
            if let Ok(mut catalog) = state.media_catalog.write() {
                catalog.insert_series(s.clone());
            }
            state.persist_catalog_snapshot_and_mtimes().await;
        }
        return Ok((
            StatusCode::OK,
            Json(json!({
                "media_id": media_id,
                "enriched": enriched,
                "offline_only": false,
                "has_poster": s.poster_path.is_some(),
                "has_backdrop": s.backdrop_path.is_some(),
            })),
        )
            .into_response());
    }

    Err(ApiErrorResponse::not_found(format!(
        "Media '{media_id}' not found"
    )))
}

/// Lists all custom user tags and item counts for the authenticated profile: `GET /api/v1/media/tags`.
pub async fn list_user_tags(
    State(state): State<AppState>,
    session: AuthenticatedSession,
) -> Result<Response, ApiErrorResponse> {
    let profile_id = session.profile_id().unwrap_or_else(|| session.account_id());
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut item_tags: BTreeMap<String, Vec<String>> = BTreeMap::new();
    if let Ok(tags_map) = state.user_tags.read() {
        for ((pid, entity_id), tag_list) in tags_map.iter() {
            if pid == profile_id
                && (!state.root_acls.is_enforced()
                    || can_read_media_id(&state, session.account_id(), session.role(), entity_id))
            {
                if !tag_list.is_empty() {
                    item_tags.insert(entity_id.clone(), tag_list.clone());
                }
                for t in tag_list {
                    *counts.entry(t.clone()).or_insert(0) += 1;
                }
            }
        }
    }
    let items: Vec<serde_json::Value> = counts
        .into_iter()
        .map(|(tag, count)| json!({ "tag": tag, "count": count }))
        .collect();
    Ok((
        StatusCode::OK,
        Json(json!({ "tags": items, "item_tags": item_tags })),
    )
        .into_response())
}

/// Returns custom user tags attached to `{media_id}` for the authenticated profile.
pub async fn get_item_tags(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(media_id): Path<String>,
) -> Result<Response, ApiErrorResponse> {
    if state.root_acls.is_enforced()
        && !can_read_media_id(&state, session.account_id(), session.role(), &media_id)
    {
        return Err(ApiErrorResponse::forbidden(
            "MEDIA_ACL_DENIED",
            format!("You do not have permission to view tags for '{media_id}'"),
        ));
    }
    let profile_id = session.profile_id().unwrap_or_else(|| session.account_id());
    let tags = state
        .user_tags
        .read()
        .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?
        .get(&(profile_id.to_string(), media_id.clone()))
        .cloned()
        .unwrap_or_default();
    Ok((
        StatusCode::OK,
        Json(json!({ "media_id": media_id, "tags": tags })),
    )
        .into_response())
}

/// Attaches a custom user tag to `{media_id}`: `POST /api/v1/media/items/{media_id}/tags`.
pub async fn add_item_tag(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(media_id): Path<String>,
    Json(req): Json<AddTagRequest>,
) -> Result<Response, ApiErrorResponse> {
    if state.root_acls.is_enforced()
        && !can_read_media_id(&state, session.account_id(), session.role(), &media_id)
    {
        return Err(ApiErrorResponse::forbidden(
            "MEDIA_ACL_DENIED",
            format!("You do not have permission to tag '{media_id}'"),
        ));
    }
    let norm = req.tag.trim().to_lowercase();
    if norm.is_empty() || norm.len() > 32 {
        return Err(ApiErrorResponse::bad_request(
            "Tag must be between 1 and 32 characters",
        ));
    }
    let profile_id = session.profile_id().unwrap_or_else(|| session.account_id());
    let tags = {
        let mut map = state
            .user_tags
            .write()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
        let entry = map
            .entry((profile_id.to_string(), media_id.clone()))
            .or_default();
        if !entry.contains(&norm) {
            entry.push(norm.clone());
            entry.sort();
        }
        entry.clone()
    };
    let created_at = now_rfc3339();
    state
        .persist_tag_add(profile_id, &media_id, &norm, &created_at)
        .await;
    Ok((
        StatusCode::OK,
        Json(json!({ "media_id": media_id, "tags": tags })),
    )
        .into_response())
}

/// Detaches a custom user tag from `{media_id}`: `DELETE /api/v1/media/items/{media_id}/tags/{tag}`.
pub async fn remove_item_tag(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path((media_id, tag)): Path<(String, String)>,
) -> Result<Response, ApiErrorResponse> {
    let norm = tag.trim().to_lowercase();
    let profile_id = session.profile_id().unwrap_or_else(|| session.account_id());
    let tags = {
        let mut map = state
            .user_tags
            .write()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
        if let Some(entry) = map.get_mut(&(profile_id.to_string(), media_id.clone())) {
            entry.retain(|t| t != &norm);
            entry.clone()
        } else {
            Vec::new()
        }
    };
    state.persist_tag_remove(profile_id, &media_id, &norm).await;
    Ok((
        StatusCode::OK,
        Json(json!({ "media_id": media_id, "tags": tags })),
    )
        .into_response())
}

/// Maps a static image MIME type to a canonical file extension for R2 keys.
fn extension_for_mime(mime: &str) -> &'static str {
    if mime.eq_ignore_ascii_case("image/png") {
        "png"
    } else if mime.eq_ignore_ascii_case("image/webp") {
        "webp"
    } else {
        "jpg"
    }
}

fn current_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn try_r2_cdn_redirect(
    mirror: Option<&R2AssetMirror>,
    asset: &R2AssetKind,
    cdn_redirect: bool,
) -> Option<Response> {
    if !cdn_redirect {
        return None;
    }
    let m = mirror?;
    let object_key = asset.object_key();
    if !m.is_mirrored(&object_key) {
        return None;
    }
    let cdn_url = m.resolve_asset_url(&object_key, current_unix_secs()).ok()?;
    let location = HeaderValue::from_str(&cdn_url).ok()?;
    let mut resp = Response::new(Body::empty());
    *resp.status_mut() = StatusCode::TEMPORARY_REDIRECT;
    resp.headers_mut()
        .insert(header::LOCATION, location.clone());
    resp.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=300"),
    );
    resp.headers_mut()
        .insert(HeaderName::from_static("x-umh-r2-cdn-url"), location);
    Some(resp)
}

fn build_cached_asset_response_with_r2(
    asset: R2AssetKind,
    bytes: Vec<u8>,
    mime: &'static str,
    thumb_cache_header: Option<&'static str>,
    cdn_redirect: bool,
) -> Response {
    build_cached_asset_response_with_mirror(
        R2AssetMirror::global(),
        asset,
        bytes,
        mime,
        thumb_cache_header,
        cdn_redirect,
        true,
    )
}

fn build_cached_asset_response_with_mirror(
    mirror: Option<&R2AssetMirror>,
    asset: R2AssetKind,
    bytes: Vec<u8>,
    mime: &'static str,
    thumb_cache_header: Option<&'static str>,
    cdn_redirect: bool,
    spawn_background_mirror: bool,
) -> Response {
    if let Some(redirect) = try_r2_cdn_redirect(mirror, &asset, cdn_redirect) {
        return redirect;
    }

    let mut mirrored_cdn_header: Option<HeaderValue> = None;
    if let Some(m) = mirror {
        let key = asset.object_key();
        if m.is_mirrored(&key) {
            if let Ok(url) = m.resolve_asset_url(&key, current_unix_secs()) {
                mirrored_cdn_header = HeaderValue::from_str(&url).ok();
            }
        } else if spawn_background_mirror && !bytes.is_empty() {
            let mirror_owned = m.clone();
            let payload_owned = bytes.clone();
            tokio::spawn(async move {
                if let Err(err) = mirror_owned
                    .mirror_bytes(&asset, &payload_owned, mime)
                    .await
                {
                    tracing::debug!(error = %err, "Background R2 asset mirror skipped/failed");
                }
            });
        }
    }

    let mut resp = (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, mime),
            (header::CACHE_CONTROL, "private, max-age=86400"),
        ],
        Body::from(bytes),
    )
        .into_response();

    if let Some(cache_tag) = thumb_cache_header {
        resp.headers_mut().insert(
            HeaderName::from_static("x-umh-thumb-cache"),
            HeaderValue::from_static(cache_tag),
        );
    }
    if let Some(cdn_hdr) = mirrored_cdn_header {
        resp.headers_mut()
            .insert(HeaderName::from_static("x-umh-r2-cdn-url"), cdn_hdr);
    }
    resp
}

/// Resolved Cloudflare R2 CDN or SigV4 presigned URLs for a media item (`Subphase 2.2.1`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaCdnUrlsResponse {
    /// Target media catalog identifier.
    pub media_id: String,
    /// Whether Cloudflare R2 asset mirroring is configured on this Hub.
    pub r2_enabled: bool,
    /// Optional poster artwork URL (if mirrored or requested via R2 CDN).
    pub poster_url: Option<String>,
    /// Optional backdrop artwork URL (if mirrored or requested via R2 CDN).
    pub backdrop_url: Option<String>,
    /// Optional video thumbnail URL (if mirrored or requested via R2 CDN).
    pub thumbnail_url: Option<String>,
    /// Optional 320px photo thumbnail URL (if mirrored).
    pub photo_thumb_320_url: Option<String>,
    /// Optional 1080px photo thumbnail URL (if mirrored).
    pub photo_thumb_1080_url: Option<String>,
    /// Optional WebVTT trickplay cues URL (if mirrored).
    pub trickplay_cues_url: Option<String>,
    /// Sample mirrored trickplay frame URLs (`bucket_secs` ascending).
    pub trickplay_frame_urls: Vec<String>,
}

fn build_media_cdn_urls_with_mirror(
    mirror: Option<&R2AssetMirror>,
    catalog: &MediaCatalog,
    media_id: &str,
    unix_secs: u64,
) -> MediaCdnUrlsResponse {
    let Some(m) = mirror else {
        return MediaCdnUrlsResponse {
            media_id: media_id.to_string(),
            r2_enabled: false,
            poster_url: None,
            backdrop_url: None,
            thumbnail_url: None,
            photo_thumb_320_url: None,
            photo_thumb_1080_url: None,
            trickplay_cues_url: None,
            trickplay_frame_urls: Vec::new(),
        };
    };

    let resolve_if_mirrored = |asset: R2AssetKind| -> Option<String> {
        let key = asset.object_key();
        if m.is_mirrored(&key) {
            m.resolve_asset_url(&key, unix_secs).ok()
        } else {
            None
        }
    };

    let poster_url = ["jpg", "png", "webp"].into_iter().find_map(|ext| {
        resolve_if_mirrored(R2AssetKind::Poster {
            media_id: media_id.to_string(),
            kind: "poster".to_string(),
            ext: ext.to_string(),
        })
    });
    let backdrop_url = ["jpg", "png", "webp"].into_iter().find_map(|ext| {
        resolve_if_mirrored(R2AssetKind::Poster {
            media_id: media_id.to_string(),
            kind: "backdrop".to_string(),
            ext: ext.to_string(),
        })
    });
    let thumbnail_url = resolve_if_mirrored(R2AssetKind::MediaThumb {
        media_id: media_id.to_string(),
    });
    let photo_thumb_320_url = resolve_if_mirrored(R2AssetKind::PhotoThumb {
        photo_id: media_id.to_string(),
        size_px: 320,
    });
    let photo_thumb_1080_url = resolve_if_mirrored(R2AssetKind::PhotoThumb {
        photo_id: media_id.to_string(),
        size_px: 1080,
    });
    let trickplay_cues_url = resolve_if_mirrored(R2AssetKind::TrickplayCues {
        media_id: media_id.to_string(),
    });

    let duration_secs = resolve_thumbnail_source(catalog, media_id)
        .map(|(_, d, _)| u64::from(d))
        .unwrap_or(0);
    let max_bucket = duration_secs.clamp(0, 14_400);
    let mut trickplay_frame_urls = Vec::new();
    let mut bucket = 0u64;
    while bucket <= max_bucket && trickplay_frame_urls.len() < 240 {
        if let Some(url) = resolve_if_mirrored(R2AssetKind::TrickplayFrame {
            media_id: media_id.to_string(),
            bucket_secs: bucket,
        }) {
            trickplay_frame_urls.push(url);
        }
        bucket = bucket.saturating_add(10);
    }

    MediaCdnUrlsResponse {
        media_id: media_id.to_string(),
        r2_enabled: true,
        poster_url,
        backdrop_url,
        thumbnail_url,
        photo_thumb_320_url,
        photo_thumb_1080_url,
        trickplay_cues_url,
        trickplay_frame_urls,
    }
}

/// Returns Cloudflare R2 mirror configuration telemetry & quota consumption (`RequireAdmin`).
///
/// `GET /api/v1/media/r2/status`
pub async fn get_r2_status(RequireAdmin(_): RequireAdmin) -> Response {
    if let Some(mirror) = R2AssetMirror::global() {
        (StatusCode::OK, Json(json!(mirror.status()))).into_response()
    } else {
        (
            StatusCode::OK,
            Json(json!({
                "enabled": false,
                "bucket": serde_json::Value::Null,
                "public_base_url": serde_json::Value::Null,
                "used_bytes": 0,
                "max_total_bytes": umh_media::r2_cache::DEFAULT_R2_MAX_TOTAL_BYTES,
                "mirrored_objects": 0,
            })),
        )
            .into_response()
    }
}

/// Resolves signed or public Cloudflare R2 CDN URLs for mirrored item artwork/thumbnails/trickplay.
///
/// `GET /api/v1/media/items/{media_id}/cdn-urls`
pub async fn get_media_cdn_urls(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(media_id): Path<String>,
) -> Result<Response, ApiErrorResponse> {
    if state.root_acls.is_enforced()
        && !can_read_media_id(&state, session.account_id(), session.role(), &media_id)
    {
        return Err(ApiErrorResponse::forbidden(
            "MEDIA_ACL_DENIED",
            format!("You do not have permission to access CDN URLs for '{media_id}'"),
        ));
    }

    let source_path = {
        let catalog = state
            .media_catalog
            .read()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
        resolve_thumbnail_source(&catalog, &media_id)
            .map(|(p, _, _)| p)
            .or_else(|| {
                catalog.get_series(&media_id).and_then(|s| {
                    s.seasons
                        .first()
                        .and_then(|sec| sec.episodes.first())
                        .and_then(|e| e.versions.first().map(|v| v.file_id.clone()))
                })
            })
            .ok_or_else(|| ApiErrorResponse::not_found(format!("Media '{media_id}' not found")))?
    };

    if !can_read_file_path(&state, session.account_id(), session.role(), &source_path) {
        return Err(ApiErrorResponse::forbidden(
            "MEDIA_ACL_DENIED",
            format!("You do not have permission to access CDN URLs for '{media_id}'"),
        ));
    }

    let payload = {
        let catalog = state
            .media_catalog
            .read()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
        build_media_cdn_urls_with_mirror(
            R2AssetMirror::global(),
            &catalog,
            &media_id,
            current_unix_secs(),
        )
    };
    Ok((StatusCode::OK, Json(payload)).into_response())
}

/// Builds and returns the media library and watch history sub-router.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/search", get(search_media))
        .route("/media/r2/status", get(get_r2_status))
        .route("/media/movies", get(list_movies))
        .route("/media/movies/{id}", get(get_movie))
        .route("/media/series", get(list_series))
        .route("/media/series/{id}", get(get_series))
        .route("/media/tracks", get(list_tracks))
        .route("/media/photos", get(list_photos))
        .route("/media/photos/timeline", get(get_photo_timeline))
        .route("/media/photos/map", get(get_photo_map))
        .route("/media/photos/{photo_id}/file", get(get_photo_file))
        .route(
            "/media/photos/{photo_id}/thumbnail",
            get(get_photo_thumbnail),
        )
        .route(
            "/media/items/{media_id}/thumbnail",
            get(get_media_thumbnail),
        )
        .route(
            "/media/items/{media_id}/artwork/{kind}",
            get(get_media_artwork),
        )
        .route("/media/items/{media_id}/cdn-urls", get(get_media_cdn_urls))
        .route("/media/items/{media_id}/enrich", post(enrich_media_item))
        .route("/media/tags", get(list_user_tags))
        .route(
            "/media/items/{media_id}/tags",
            get(get_item_tags).post(add_item_tag),
        )
        .route(
            "/media/items/{media_id}/tags/{tag}",
            delete(remove_item_tag),
        )
        .route("/media/search", get(search_media))
        .route("/media/scan", post(trigger_scan))
        .route("/media/scan/status", get(get_scan_status))
        .route("/media/watch-history", get(list_watch_history))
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
        .route("/media/favorites", get(list_favorites))
        .route(
            "/media/favorites/{media_id}",
            post(add_favorite).delete(remove_favorite),
        )
        .route("/favorites", get(list_favorites))
        .route(
            "/favorites/{media_id}",
            post(add_favorite).delete(remove_favorite),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };
    use umh_media::r2_cache::{
        R2CacheConfig, DEFAULT_R2_MAX_ASSET_BYTES, DEFAULT_R2_MAX_TOTAL_BYTES,
    };

    async fn mock_r2_mirror() -> R2AssetMirror {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind local mock R2 listener");
        let addr = listener.local_addr().expect("local addr");
        tokio::spawn(async move {
            for _ in 0..4 {
                if let Ok((mut stream, _)) = listener.accept().await {
                    tokio::spawn(async move {
                        let mut buf = vec![0u8; 4096];
                        let _ = stream.read(&mut buf).await;
                        let _ = stream
                            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n")
                            .await;
                    });
                }
            }
        });

        R2AssetMirror::new(R2CacheConfig {
            endpoint: format!("http://{addr}"),
            bucket: "umh-media-cache".to_string(),
            region: "auto".to_string(),
            access_key_id: "AKIAIOSFODNN7EXAMPLE".to_string(),
            secret_access_key: "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY".to_string(),
            public_base_url: Some("https://cdn.example.com".to_string()),
            presign_ttl_secs: 3600,
            max_total_bytes: DEFAULT_R2_MAX_TOTAL_BYTES,
            max_asset_bytes: DEFAULT_R2_MAX_ASSET_BYTES,
        })
    }

    #[tokio::test]
    async fn cached_asset_response_attaches_cdn_header_and_redirects_when_mirrored() {
        let mirror = mock_r2_mirror().await;
        let asset = R2AssetKind::Poster {
            media_id: "mov-123".to_string(),
            kind: "poster".to_string(),
            ext: "jpg".to_string(),
        };
        let url = mirror
            .mirror_bytes(&asset, b"fake-jpeg-payload", "image/jpeg")
            .await
            .expect("mirror bytes to local mock");
        assert_eq!(url, "https://cdn.example.com/posters/mov-123/poster.jpg");

        let direct = build_cached_asset_response_with_mirror(
            Some(&mirror),
            asset.clone(),
            b"fake-jpeg-payload".to_vec(),
            "image/jpeg",
            Some("HIT"),
            false,
            false,
        );
        assert_eq!(direct.status(), StatusCode::OK);
        assert_eq!(
            direct
                .headers()
                .get("x-umh-r2-cdn-url")
                .and_then(|v| v.to_str().ok()),
            Some("https://cdn.example.com/posters/mov-123/poster.jpg")
        );
        assert_eq!(
            direct
                .headers()
                .get("x-umh-thumb-cache")
                .and_then(|v| v.to_str().ok()),
            Some("HIT")
        );

        let redirect = build_cached_asset_response_with_mirror(
            Some(&mirror),
            asset,
            b"fake-jpeg-payload".to_vec(),
            "image/jpeg",
            None,
            true,
            false,
        );
        assert_eq!(redirect.status(), StatusCode::TEMPORARY_REDIRECT);
        assert_eq!(
            redirect
                .headers()
                .get(header::LOCATION)
                .and_then(|v| v.to_str().ok()),
            Some("https://cdn.example.com/posters/mov-123/poster.jpg")
        );
    }

    #[tokio::test]
    async fn media_cdn_urls_resolves_mirrored_poster_thumb_and_trickplay() {
        let mirror = mock_r2_mirror().await;
        let poster = R2AssetKind::Poster {
            media_id: "mov-999".to_string(),
            kind: "poster".to_string(),
            ext: "jpg".to_string(),
        };
        let cues = R2AssetKind::TrickplayCues {
            media_id: "mov-999".to_string(),
        };
        let frame = R2AssetKind::TrickplayFrame {
            media_id: "mov-999".to_string(),
            bucket_secs: 10,
        };
        mirror
            .mirror_bytes(&poster, b"poster", "image/jpeg")
            .await
            .expect("mirror poster");
        mirror
            .mirror_bytes(&cues, b"WEBVTT\n", "text/vtt")
            .await
            .expect("mirror cues");
        mirror
            .mirror_bytes(&frame, b"frame", "image/jpeg")
            .await
            .expect("mirror frame");

        let mut catalog = MediaCatalog::default();
        catalog.insert_movie(Movie {
            id: "mov-999".to_string(),
            file_id: "G:/Media/test.mkv".to_string(),
            title: "Test Movie".to_string(),
            sort_title: "test movie".to_string(),
            original_title: None,
            release_year: Some(2025),
            duration_secs: 120,
            overview: None,
            tagline: None,
            content_rating: ContentRating::NotRated,
            genres: Vec::new(),
            studio: None,
            directors: Vec::new(),
            writers: Vec::new(),
            cast: Vec::new(),
            poster_path: None,
            backdrop_path: None,
            community_rating: None,
            versions: vec![MediaVersion {
                version_id: "v1".to_string(),
                file_id: "G:/Media/test.mkv".to_string(),
                host_id: "local".to_string(),
                resolution: ResolutionLabel::Res1080p,
                width: 1920,
                height: 1080,
                video_codec: "h264".to_string(),
                bitrate_kbps: 5000,
                hdr: HdrFormat::Sdr,
                frame_rate: 24.0,
                audio_streams: Vec::new(),
                subtitle_streams: Vec::new(),
                edition: None,
            }],
            created_at: "2026-01-01T00:00:00Z".to_string(),
            updated_at: "2026-01-01T00:00:00Z".to_string(),
        });

        let resolved =
            build_media_cdn_urls_with_mirror(Some(&mirror), &catalog, "mov-999", 1_700_000_000);
        assert!(resolved.r2_enabled);
        assert_eq!(
            resolved.poster_url.as_deref(),
            Some("https://cdn.example.com/posters/mov-999/poster.jpg")
        );
        assert_eq!(
            resolved.trickplay_cues_url.as_deref(),
            Some("https://cdn.example.com/trickplay/mov-999/cues.vtt")
        );
        assert_eq!(
            resolved.trickplay_frame_urls,
            vec!["https://cdn.example.com/trickplay/mov-999/10.jpg".to_string()]
        );
    }
}
