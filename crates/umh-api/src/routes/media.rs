//! Media Library catalog querying, metadata inspection, incremental scanner, and watch history endpoints (`FR-MED-001`..`008`).

use std::{
    collections::BTreeMap,
    path::{Path as FsPath, PathBuf},
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::{header, HeaderMap, StatusCode},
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
    probe::MediaProber,
    scanner::{QuarantineEntry, ScannerPhase},
    taxonomy::{
        AudioChannels, AudioCodec, ContentRating, Genre, HdrFormat, ResolutionLabel, SeriesStatus,
    },
};

use crate::{
    middleware::{
        auth::{AuthenticatedSession, RequireAdmin},
        error::ApiErrorResponse,
    },
    routes::streaming::{authenticate_stream_request, StreamAuthQuery},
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
    _session: AuthenticatedSession,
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
    _session: AuthenticatedSession,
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
    _session: AuthenticatedSession,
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
    _session: AuthenticatedSession,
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
    _session: AuthenticatedSession,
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
        catalog.all_tracks().into_iter().cloned().collect()
    };

    Ok((StatusCode::OK, Json(tracks)).into_response())
}

/// Handler to list photos: `GET /api/v1/media/photos`.
pub async fn list_photos(
    State(state): State<AppState>,
    _session: AuthenticatedSession,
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
    _session: AuthenticatedSession,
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

    for track in catalog.all_tracks() {
        if track.title.to_lowercase().contains(&q)
            || track.artist.to_lowercase().contains(&q)
            || track.album.to_lowercase().contains(&q)
        {
            response.tracks.push(track.clone());
        }
    }

    for photo in catalog.all_photos() {
        if photo.title.to_lowercase().contains(&q) {
            response.photos.push(photo.clone());
        }
    }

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
                discovered_photos.push(Photo {
                    id: format!("photo-{short_id}"),
                    file_id: file_str.clone(),
                    title: if clean_title.is_empty() {
                        file_stem.to_string()
                    } else {
                        clean_title
                    },
                    date_taken: Some(now_rfc3339()),
                    width: 1920,
                    height: 1080,
                    orientation: None,
                    camera_make: None,
                    camera_model: None,
                    lens_model: None,
                    iso: None,
                    exposure_time_sec: None,
                    f_number: None,
                    focal_length_mm: None,
                    has_gps: false,
                    thumbnail_path: None,
                });
            }
            MediaDomain::Movie | MediaDomain::Series | MediaDomain::HomeVideo => {
                if parse_episode_numbers(file_stem).is_some() {
                    let parent_name = path
                        .parent()
                        .and_then(|p| p.file_name())
                        .and_then(|n| n.to_str());
                    let series_title = extract_series_title(file_stem, parent_name);
                    let series_hash = blake3::hash(series_title.to_lowercase().as_bytes()).to_hex();
                    let series_id = format!("series-{}", &series_hash[..16]);

                    let mut episode = resolve_episode_metadata(
                        &format!("ep-{short_id}"),
                        &series_id,
                        &file_str,
                        &file_str,
                        &host_id,
                        probe_opt.as_ref(),
                        None,
                        None,
                    );
                    if episode.versions.is_empty() {
                        let ver_id = format!("ver-{short_id}");
                        episode
                            .versions
                            .push(fallback_media_version(&ver_id, &file_str, &host_id));
                    }

                    let season_num = episode.season_number;
                    let series_entry =
                        discovered_series
                            .entry(series_id.clone())
                            .or_insert_with(|| Series {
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
                            });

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
                    let mut movie = resolve_movie_metadata(
                        &format!("movie-{short_id}"),
                        &file_str,
                        &host_id,
                        probe_opt.as_ref(),
                        None,
                        None,
                    );
                    if movie.versions.is_empty() {
                        let ver_id = format!("ver-{short_id}");
                        movie
                            .versions
                            .push(fallback_media_version(&ver_id, &file_str, &host_id));
                    }
                    discovered_movies.push(movie);
                }
            }
            _ => {}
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

/// Handler to list all watch history progress entries for the current profile: `GET /api/v1/media/watch-history`.
pub async fn list_watch_history(
    State(state): State<AppState>,
    session: AuthenticatedSession,
) -> Result<Response, ApiErrorResponse> {
    let profile_id = session.profile_id().unwrap_or_else(|| session.account_id());
    let records = state.watch_history.get_profile_history(profile_id);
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

/// Streams a scanned personal photo safely with MIME inference: `GET /api/v1/media/photos/{photo_id}/file`.
pub async fn get_photo_file(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<StreamAuthQuery>,
    Path(photo_id): Path<String>,
) -> Result<Response, ApiErrorResponse> {
    let _claims = authenticate_stream_request(&state, &headers, query.token.as_deref())?;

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
pub async fn get_media_thumbnail(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<StreamAuthQuery>,
    Path(media_id): Path<String>,
) -> Result<Response, ApiErrorResponse> {
    let _claims = authenticate_stream_request(&state, &headers, query.token.as_deref())?;

    let (source_path, duration_secs, is_photo) = {
        let catalog = state
            .media_catalog
            .read()
            .map_err(|e| ApiErrorResponse::internal_error(e.to_string()))?;
        resolve_thumbnail_source(&catalog, &media_id)
            .ok_or_else(|| ApiErrorResponse::not_found(format!("Media '{media_id}' not found")))?
    };

    if is_photo {
        let bytes = tokio::fs::read(&source_path).await.map_err(|_| {
            ApiErrorResponse::not_found(format!("Photo thumbnail for '{media_id}' unavailable"))
        })?;
        let mime = infer_photo_mime(FsPath::new(&source_path));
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
            return Ok((
                StatusCode::OK,
                [
                    (header::CONTENT_TYPE, "image/jpeg"),
                    (header::CACHE_CONTROL, "private, max-age=86400"),
                ],
                Body::from(bytes),
            )
                .into_response());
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

    // Check cache again after acquiring semaphore
    if let Ok(bytes) = tokio::fs::read(&thumb_path).await {
        if bytes.len() > 256 {
            return Ok((
                StatusCode::OK,
                [
                    (header::CONTENT_TYPE, "image/jpeg"),
                    (header::CACHE_CONTROL, "private, max-age=86400"),
                ],
                Body::from(bytes),
            )
                .into_response());
        }
    }

    let target_seek = if duration_secs > 20 {
        (f64::from(duration_secs) * 0.12).clamp(12.0, 90.0)
    } else if duration_secs > 3 {
        f64::from(duration_secs) * 0.3
    } else {
        0.5
    };

    let extracted = extract_video_frame_jpeg(&source_path, target_seek, &thumb_path).await
        || extract_video_frame_jpeg(&source_path, 0.5, &thumb_path).await;

    if extracted {
        if let Ok(bytes) = tokio::fs::read(&thumb_path).await {
            return Ok((
                StatusCode::OK,
                [
                    (header::CONTENT_TYPE, "image/jpeg"),
                    (header::CACHE_CONTROL, "private, max-age=86400"),
                ],
                Body::from(bytes),
            )
                .into_response());
        }
    }

    Err(ApiErrorResponse::not_found(format!(
        "Thumbnail unavailable for '{media_id}'"
    )))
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
        .route("/media/photos/{photo_id}/file", get(get_photo_file))
        .route(
            "/media/items/{media_id}/thumbnail",
            get(get_media_thumbnail),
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
}
