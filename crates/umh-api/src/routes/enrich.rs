//! Local NFO/sidecar enrichment, `data/artwork/` disk caching, and opt-in TMDb metadata fetcher (`Subphase 3.2.1`).

#![forbid(unsafe_code)]

use std::{
    path::{Path as FsPath, PathBuf},
    process::Stdio,
    time::Duration,
};
use tracing::{debug, warn};
use umh_media::{
    models::{Movie, Series},
    nfo::parse_nfo,
    taxonomy::{ContentRating, Genre, SeriesStatus},
};

use crate::state::AppState;

/// Returns configured TMDb API key if opt-in online enrichment is enabled (`UMH_TMDB_API_KEY`).
pub(crate) fn tmdb_api_key() -> Option<String> {
    std::env::var("UMH_TMDB_API_KEY")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn tmdb_base_url() -> String {
    std::env::var("UMH_TMDB_BASE_URL")
        .ok()
        .map(|s| s.trim().trim_end_matches('/').to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "https://api.themoviedb.org/3".to_string())
}

fn tmdb_image_base_url() -> String {
    std::env::var("UMH_TMDB_IMAGE_BASE_URL")
        .ok()
        .map(|s| s.trim().trim_end_matches('/').to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "https://image.tmdb.org/t/p/w780".to_string())
}

pub(crate) fn sanitize_artwork_id(media_id: &str) -> String {
    media_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

pub(crate) fn artwork_cache_path(artwork_dir: &FsPath, media_id: &str, kind: &str) -> PathBuf {
    let safe_id = sanitize_artwork_id(media_id);
    let safe_kind = if kind.eq_ignore_ascii_case("backdrop") {
        "backdrop"
    } else {
        "poster"
    };
    artwork_dir.join(format!("{safe_id}_{safe_kind}.jpg"))
}

pub(crate) fn cache_local_artwork_file(
    artwork_dir: &FsPath,
    media_id: &str,
    kind: &str,
    source_file: &str,
) -> Option<PathBuf> {
    let src = FsPath::new(source_file);
    if !src.is_file() {
        return None;
    }
    let bytes = std::fs::read(src).ok()?;
    if bytes.len() < 64 {
        return None;
    }
    if std::fs::create_dir_all(artwork_dir).is_err() {
        return None;
    }
    let dest = artwork_cache_path(artwork_dir, media_id, kind);
    if std::fs::write(&dest, &bytes).is_ok() {
        Some(dest)
    } else {
        None
    }
}

pub(crate) fn infer_image_mime(path: &FsPath, bytes: &[u8]) -> &'static str {
    if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47]) {
        return "image/png";
    }
    if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        return "image/webp";
    }
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        _ => "image/jpeg",
    }
}

pub(crate) async fn read_cached_or_local_artwork(
    artwork_dir: &FsPath,
    media_id: &str,
    kind: &str,
    fallback_path: Option<&str>,
) -> Option<(Vec<u8>, &'static str)> {
    let cached = artwork_cache_path(artwork_dir, media_id, kind);
    if let Ok(bytes) = tokio::fs::read(&cached).await {
        if bytes.len() > 64 {
            let mime = infer_image_mime(&cached, &bytes);
            return Some((bytes, mime));
        }
    }
    if let Some(src) = fallback_path {
        let p = FsPath::new(src);
        if let Ok(bytes) = tokio::fs::read(p).await {
            if bytes.len() > 64 {
                let mime = infer_image_mime(p, &bytes);
                return Some((bytes, mime));
            }
        }
    }
    None
}

/// Discovers `tvshow.nfo`, `poster.*`, and `fanart.*`/`backdrop.*` in a series folder (and parent folder if season sub-dir).
pub(crate) fn apply_series_sidecars_and_nfo(
    series: &mut Series,
    episode_file: &FsPath,
    artwork_dir: &FsPath,
) {
    let mut candidate_dirs = Vec::new();
    if let Some(parent) = episode_file.parent() {
        candidate_dirs.push(parent.to_path_buf());
        if let Some(grandparent) = parent.parent() {
            let parent_name = parent
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if parent_name.starts_with("season")
                || parent_name.starts_with("specials")
                || (parent_name.starts_with('s')
                    && parent_name.len() <= 4
                    && parent_name[1..].chars().all(|c| c.is_ascii_digit()))
            {
                candidate_dirs.push(grandparent.to_path_buf());
            }
        }
    }

    for dir in candidate_dirs {
        let nfo_path = dir.join("tvshow.nfo");
        if nfo_path.is_file() {
            if let Ok(raw) = std::fs::read_to_string(&nfo_path) {
                if let Ok(doc) = parse_nfo(&raw) {
                    if let Some(nfo_s) = doc.as_series() {
                        if let Some(ref t) = nfo_s.title {
                            if !t.trim().is_empty() {
                                series.title = t.trim().to_string();
                            }
                        }
                        if let Some(ref o) = nfo_s.plot {
                            if !o.trim().is_empty() {
                                series.overview = Some(o.trim().to_string());
                            }
                        }
                        if nfo_s.year.is_some() {
                            series.first_aired_year = nfo_s.year;
                        }
                        if nfo_s.network.is_some() {
                            series.network = nfo_s.network.clone();
                        }
                        if nfo_s.community_rating.is_some() {
                            series.community_rating = nfo_s.community_rating;
                        }
                        if let Some(ref st) = nfo_s.status {
                            if let Some(parsed) = SeriesStatus::from_str_loose(st) {
                                series.status = parsed;
                            }
                        }
                        if let Some(ref cr) = nfo_s.content_rating {
                            let parsed_cr = ContentRating::from_str_loose(cr);
                            if parsed_cr != ContentRating::NotRated {
                                series.content_rating = parsed_cr;
                            }
                        }
                        if !nfo_s.genres.is_empty() {
                            let parsed_genres: Vec<Genre> = nfo_s
                                .genres
                                .iter()
                                .filter_map(|g| Genre::from_str_loose(g))
                                .collect();
                            if !parsed_genres.is_empty() {
                                series.genres = parsed_genres;
                            }
                        }
                    }
                }
            }
        }

        if series.poster_path.is_none() {
            for cand in [
                "poster.jpg",
                "poster.png",
                "poster.webp",
                "folder.jpg",
                "cover.jpg",
            ] {
                let p = dir.join(cand);
                if p.is_file() {
                    let s = p.to_string_lossy().to_string();
                    let _ = cache_local_artwork_file(artwork_dir, &series.id, "poster", &s);
                    series.poster_path = Some(s);
                    break;
                }
            }
        }

        if series.backdrop_path.is_none() {
            for cand in ["fanart.jpg", "backdrop.jpg", "fanart.png", "backdrop.png"] {
                let p = dir.join(cand);
                if p.is_file() {
                    let s = p.to_string_lossy().to_string();
                    let _ = cache_local_artwork_file(artwork_dir, &series.id, "backdrop", &s);
                    series.backdrop_path = Some(s);
                    break;
                }
            }
        }
    }
}

fn encode_query_component(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for b in raw.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

async fn fetch_remote_bytes_with_backoff(url: &str) -> Option<Vec<u8>> {
    const BACKOFF_MS: [u64; 2] = [200, 600];
    for (attempt, delay) in std::iter::once(&0u64).chain(BACKOFF_MS.iter()).enumerate() {
        if *delay > 0 {
            tokio::time::sleep(Duration::from_millis(*delay)).await;
        }
        let mut cmd = tokio::process::Command::new("curl");
        cmd.arg("-fsSL")
            .arg("--max-time")
            .arg("6")
            .arg(url)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        match tokio::time::timeout(Duration::from_secs(7), cmd.output()).await {
            Ok(Ok(output)) if output.status.success() && !output.stdout.is_empty() => {
                return Some(output.stdout);
            }
            other => {
                debug!(attempt, url = %url, ok = matches!(other, Ok(Ok(_))), "TMDb HTTP attempt failed");
            }
        }
    }
    None
}

async fn download_and_cache_tmdb_image(
    artwork_dir: &FsPath,
    media_id: &str,
    kind: &str,
    raw_path: Option<&str>,
    img_base: &str,
) -> Option<String> {
    let p_path = raw_path?.trim();
    if p_path.is_empty() {
        return None;
    }
    let full = if p_path.starts_with("http") {
        p_path.to_string()
    } else {
        format!("{img_base}{p_path}")
    };
    let img_bytes = fetch_remote_bytes_with_backoff(&full).await?;
    if tokio::fs::create_dir_all(artwork_dir).await.is_err() {
        return None;
    }
    let dest = artwork_cache_path(artwork_dir, media_id, kind);
    match tokio::fs::write(&dest, &img_bytes).await {
        Ok(()) => Some(dest.to_string_lossy().to_string()),
        Err(e) => {
            warn!(media_id = %media_id, kind = %kind, "Failed writing TMDb artwork cache: {e}");
            None
        }
    }
}

/// Enriches a movie using opt-in TMDb API when `UMH_TMDB_API_KEY` is configured.
/// Guaranteed zero external calls when `UMH_TMDB_API_KEY` is unset/empty.
pub(crate) async fn enrich_movie_from_tmdb(state: &AppState, movie: &mut Movie) -> bool {
    let Some(api_key) = tmdb_api_key() else {
        return false;
    };
    let year_q = movie
        .release_year
        .map(|y| format!("&year={y}"))
        .unwrap_or_default();
    let url = format!(
        "{}/search/movie?api_key={}&query={}{}",
        tmdb_base_url(),
        encode_query_component(&api_key),
        encode_query_component(&movie.title),
        year_q
    );
    let Some(raw) = fetch_remote_bytes_with_backoff(&url).await else {
        return false;
    };
    let Ok(parsed) = serde_json::from_slice::<serde_json::Value>(&raw) else {
        return false;
    };
    let Some(first) = parsed
        .get("results")
        .and_then(|r| r.as_array())
        .and_then(|a| a.first())
    else {
        return false;
    };

    let mut updated = false;
    if movie.overview.is_none() {
        if let Some(ov) = first
            .get("overview")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
        {
            movie.overview = Some(ov.trim().to_string());
            updated = true;
        }
    }
    if movie.community_rating.is_none() {
        if let Some(vote) = first
            .get("vote_average")
            .and_then(|v| v.as_f64())
            .filter(|v| *v > 0.0)
        {
            movie.community_rating = Some(vote as f32);
            updated = true;
        }
    }
    if movie.release_year.is_none() {
        if let Some(yr) = first
            .get("release_date")
            .and_then(|v| v.as_str())
            .and_then(|s| s.get(0..4))
            .and_then(|y| y.parse::<i32>().ok())
        {
            movie.release_year = Some(yr);
            updated = true;
        }
    }

    let artwork_dir = state.artwork_dir();
    let img_base = tmdb_image_base_url();
    if let Some(dest) = download_and_cache_tmdb_image(
        &artwork_dir,
        &movie.id,
        "poster",
        first.get("poster_path").and_then(|v| v.as_str()),
        &img_base,
    )
    .await
    {
        movie.poster_path = Some(dest);
        updated = true;
    }
    if let Some(dest) = download_and_cache_tmdb_image(
        &artwork_dir,
        &movie.id,
        "backdrop",
        first.get("backdrop_path").and_then(|v| v.as_str()),
        &img_base,
    )
    .await
    {
        movie.backdrop_path = Some(dest);
        updated = true;
    }
    updated
}

/// Enriches a TV series using opt-in TMDb API when `UMH_TMDB_API_KEY` is configured.
/// Guaranteed zero external calls when `UMH_TMDB_API_KEY` is unset/empty.
pub(crate) async fn enrich_series_from_tmdb(state: &AppState, series: &mut Series) -> bool {
    let Some(api_key) = tmdb_api_key() else {
        return false;
    };
    let url = format!(
        "{}/search/tv?api_key={}&query={}",
        tmdb_base_url(),
        encode_query_component(&api_key),
        encode_query_component(&series.title),
    );
    let Some(raw) = fetch_remote_bytes_with_backoff(&url).await else {
        return false;
    };
    let Ok(parsed) = serde_json::from_slice::<serde_json::Value>(&raw) else {
        return false;
    };
    let Some(first) = parsed
        .get("results")
        .and_then(|r| r.as_array())
        .and_then(|a| a.first())
    else {
        return false;
    };

    let mut updated = false;
    if let Some(ov) = first
        .get("overview")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
    {
        series.overview = Some(ov.trim().to_string());
        updated = true;
    }
    if series.community_rating.is_none() {
        if let Some(vote) = first
            .get("vote_average")
            .and_then(|v| v.as_f64())
            .filter(|v| *v > 0.0)
        {
            series.community_rating = Some(vote as f32);
            updated = true;
        }
    }
    if series.first_aired_year.is_none() {
        if let Some(yr) = first
            .get("first_air_date")
            .and_then(|v| v.as_str())
            .and_then(|s| s.get(0..4))
            .and_then(|y| y.parse::<i32>().ok())
        {
            series.first_aired_year = Some(yr);
            updated = true;
        }
    }

    let artwork_dir = state.artwork_dir();
    let img_base = tmdb_image_base_url();
    if let Some(dest) = download_and_cache_tmdb_image(
        &artwork_dir,
        &series.id,
        "poster",
        first.get("poster_path").and_then(|v| v.as_str()),
        &img_base,
    )
    .await
    {
        series.poster_path = Some(dest);
        updated = true;
    }
    if let Some(dest) = download_and_cache_tmdb_image(
        &artwork_dir,
        &series.id,
        "backdrop",
        first.get("backdrop_path").and_then(|v| v.as_str()),
        &img_base,
    )
    .await
    {
        series.backdrop_path = Some(dest);
        updated = true;
    }
    updated
}
