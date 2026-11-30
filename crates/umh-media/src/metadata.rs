//! Deterministic 4-layer metadata precedence resolver (`FR-MED-003`).
//!
//! Cascades metadata resolution across four authoritative tiers:
//! 1. Layer 1: Local .nfo file (Highest precedence / operator explicit override).
//! 2. Layer 2: Embedded container metadata / ID3 / MP4 tags / MKV tags.
//! 3. Layer 3: External sidecar asset discovery (Posters, backdrops, lyrics, external subtitles).
//! 4. Layer 4: Filename / directory path heuristics parsing fallback.

#![forbid(unsafe_code)]

use crate::catalog::{detect_edition, generate_sort_title, parse_episode_numbers, sanitize_title};
use crate::models::{Episode, Movie, Series, SubtitleStreamSummary, Track};
use crate::nfo::{NfoEpisode, NfoMovie, NfoSeries};
use crate::sidecar::DiscoveredSidecars;
use crate::stream_info::MediaProbeResult;
use crate::taxonomy::{AudioChannels, ContentRating, Genre, SeriesStatus};
use std::path::Path;

// ---------------------------------------------------------------------------
// Tag Extraction Helpers
// ---------------------------------------------------------------------------

fn get_probe_tag(probe: Option<&MediaProbeResult>, keys: &[&str]) -> Option<String> {
    let p = probe?;
    for &k in keys {
        // Direct match
        if let Some(val) = p.container.tags.get(k) {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
        // Case-insensitive match
        for (tag_key, tag_val) in &p.container.tags {
            if tag_key.eq_ignore_ascii_case(k) {
                let trimmed = tag_val.trim();
                if !trimmed.is_empty() {
                    return Some(trimmed.to_string());
                }
            }
        }
    }
    None
}

fn extract_year(raw: &str) -> Option<i32> {
    let trimmed = raw.trim();
    // YYYY-MM-DD or YYYY
    if let Some(first_part) = trimmed.split(['-', '/', '.', ' ']).next() {
        if first_part.len() == 4 {
            if let Ok(y) = first_part.parse::<i32>() {
                if (1880..=2100).contains(&y) {
                    return Some(y);
                }
            }
        }
    }

    // Scan for any 4-digit sequence bounded by non-digits
    let chars: Vec<char> = trimmed.chars().collect();
    for i in 0..chars.len().saturating_sub(3) {
        let is_start = i == 0 || !chars[i - 1].is_ascii_digit();
        let is_end = i + 4 == chars.len() || !chars[i + 4].is_ascii_digit();
        if is_start && is_end && chars[i..i + 4].iter().all(|c| c.is_ascii_digit()) {
            let slice: String = chars[i..i + 4].iter().collect();
            if let Ok(y) = slice.parse::<i32>() {
                if (1880..=2100).contains(&y) {
                    return Some(y);
                }
            }
        }
    }

    None
}

fn extract_track_or_disc_num(raw: &str) -> u32 {
    let trimmed = raw.trim();
    let num_part = trimmed.split(['/', ' ']).next().unwrap_or(trimmed);
    num_part.parse::<u32>().unwrap_or(1)
}

fn extract_stem(path_str: &str) -> &str {
    let filename = Path::new(path_str)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(path_str);
    if let Some(dot_idx) = filename.rfind('.') {
        if dot_idx > 0 {
            return &filename[..dot_idx];
        }
    }
    filename
}

fn build_external_subtitle_summaries(
    sidecars: Option<&DiscoveredSidecars>,
    start_index: u32,
) -> Vec<SubtitleStreamSummary> {
    let mut summaries = Vec::new();
    if let Some(sc) = sidecars {
        for (i, sub) in sc.subtitles.iter().enumerate() {
            summaries.push(SubtitleStreamSummary {
                stream_index: start_index + i as u32,
                codec: sub.codec.clone(),
                language: sub.language.clone(),
                title: sub.title.clone(),
                is_default: sub.is_default,
                is_forced: sub.is_forced,
                is_sdh: sub.is_sdh,
                is_external: true,
                external_path: Some(sub.path.clone()),
            });
        }
    }
    summaries
}

// ---------------------------------------------------------------------------
// 4-Layer Resolution Implementations
// ---------------------------------------------------------------------------

/// Resolves complete `Movie` metadata by cascading through the 4-layer precedence model (`FR-MED-003`).
pub fn resolve_movie_metadata(
    file_id: &str,
    file_path: &str,
    host_id: &str,
    probe: Option<&MediaProbeResult>,
    nfo: Option<&NfoMovie>,
    sidecars: Option<&DiscoveredSidecars>,
) -> Movie {
    let stem = extract_stem(file_path);

    // Layer 1 > Layer 2 > Layer 4: Title
    let title = nfo
        .and_then(|n| n.title.clone())
        .filter(|t| !t.trim().is_empty())
        .or_else(|| get_probe_tag(probe, &["title", "TITLE"]))
        .unwrap_or_else(|| {
            let sanitized = sanitize_title(stem);
            // If sanitized title contains a 4-digit release year, extract the base title before the year
            for part in sanitized.split_whitespace() {
                let clean_part = part.trim_matches(['(', ')', '[', ']']);
                if clean_part.len() == 4 && clean_part.chars().all(|c| c.is_ascii_digit()) {
                    if let Ok(y) = clean_part.parse::<i32>() {
                        if (1880..=2100).contains(&y) {
                            if let Some(pos) = sanitized.find(part) {
                                let base = sanitized[..pos].trim();
                                if !base.is_empty() {
                                    return base.to_string();
                                }
                            }
                        }
                    }
                }
            }
            sanitized
        });

    // Sort title: NFO sorttitle > generated from title
    let sort_title = nfo
        .and_then(|n| n.sort_title.clone())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| generate_sort_title(&title));

    // Original title: NFO > Probe
    let original_title = nfo
        .and_then(|n| n.original_title.clone())
        .or_else(|| get_probe_tag(probe, &["original_title", "ORIGINAL_TITLE", "title-sort"]));

    // Release year: NFO > Probe > Filename
    let release_year = nfo
        .and_then(|n| n.year)
        .or_else(|| {
            nfo.and_then(|n| n.premiered.as_deref())
                .and_then(extract_year)
        })
        .or_else(|| {
            get_probe_tag(probe, &["date", "year", "creation_time"]).and_then(|d| extract_year(&d))
        })
        .or_else(|| extract_year(stem));

    // Duration: Probe container duration > NFO runtime_minutes > 0
    let duration_secs = probe
        .map(|p| p.container.duration_secs.round() as u32)
        .filter(|&d| d > 0)
        .or_else(|| nfo.and_then(|n| n.runtime_minutes).map(|m| m * 60))
        .unwrap_or(0);

    // Overview / Plot: NFO plot > Probe comment/description
    let overview = nfo
        .and_then(|n| n.plot.clone())
        .filter(|p| !p.trim().is_empty())
        .or_else(|| get_probe_tag(probe, &["description", "comment", "synopsis"]));

    // Tagline: NFO > Probe
    let tagline = nfo
        .and_then(|n| n.tagline.clone())
        .or_else(|| get_probe_tag(probe, &["tagline"]));

    // Content Rating: NFO > Probe > NotRated
    let content_rating = nfo
        .and_then(|n| n.content_rating.as_deref())
        .map(ContentRating::from_str_loose)
        .filter(|&r| r != ContentRating::NotRated)
        .or_else(|| {
            get_probe_tag(probe, &["rating", "content_rating"])
                .as_deref()
                .map(ContentRating::from_str_loose)
                .filter(|&r| r != ContentRating::NotRated)
        })
        .unwrap_or(ContentRating::NotRated);

    // Genres: NFO > Probe > Empty
    let genres = if let Some(n) = nfo {
        if !n.genres.is_empty() {
            n.genres
                .iter()
                .filter_map(|g| Genre::from_str_loose(g))
                .collect()
        } else {
            Vec::new()
        }
    } else if let Some(tag_genre) = get_probe_tag(probe, &["genre", "GENRE"]) {
        tag_genre
            .split(['/', ',', ';'])
            .filter_map(Genre::from_str_loose)
            .collect()
    } else {
        Vec::new()
    };

    // Studio: NFO > Probe
    let studio = nfo
        .and_then(|n| n.studio.clone())
        .or_else(|| get_probe_tag(probe, &["publisher", "studio", "organization"]));

    // Directors: NFO > Probe
    let directors = if let Some(n) = nfo {
        if !n.directors.is_empty() {
            n.directors.clone()
        } else {
            Vec::new()
        }
    } else if let Some(dir_tag) = get_probe_tag(probe, &["director", "artist"]) {
        dir_tag
            .split([';', ','])
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    } else {
        Vec::new()
    };

    // Writers: NFO > Probe
    let writers = if let Some(n) = nfo {
        if !n.writers.is_empty() {
            n.writers.clone()
        } else {
            Vec::new()
        }
    } else if let Some(w_tag) = get_probe_tag(probe, &["writer", "composer"]) {
        w_tag
            .split([';', ','])
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    } else {
        Vec::new()
    };

    // Cast: NFO actors
    let cast = nfo.map(|n| n.actors.clone()).unwrap_or_default();

    // Layer 3 > Layer 1: Poster and Backdrop artwork
    let poster_path = sidecars
        .and_then(|s| s.poster.as_ref())
        .map(|p| p.path.clone())
        .or_else(|| nfo.and_then(|n| n.poster_path.clone()));

    let backdrop_path = sidecars
        .and_then(|s| s.backdrop.as_ref())
        .map(|b| b.path.clone())
        .or_else(|| nfo.and_then(|n| n.backdrop_path.clone()));

    // Community rating
    let community_rating = nfo
        .and_then(|n| n.community_rating)
        .or_else(|| get_probe_tag(probe, &["rating"]).and_then(|r| r.parse::<f32>().ok()));

    // Construct MediaVersion with embedded and external sidecar subtitles
    let edition = detect_edition(stem);
    let mut versions = Vec::new();
    if let Some(p) = probe {
        let version_id = format!("v-{}", blake3::hash(file_id.as_bytes()).to_hex());
        if let Some(mut mv) = p.to_media_version(&version_id, file_id, host_id, edition.as_deref())
        {
            let ext_subs = build_external_subtitle_summaries(sidecars, 1000);
            mv.subtitle_streams.extend(ext_subs);
            versions.push(mv);
        }
    }

    let movie_id = format!("movie-{}", blake3::hash(file_id.as_bytes()).to_hex());

    Movie {
        id: movie_id,
        file_id: file_id.to_string(),
        title,
        sort_title,
        original_title,
        release_year,
        duration_secs,
        overview,
        tagline,
        content_rating,
        genres,
        studio,
        directors,
        writers,
        cast,
        poster_path,
        backdrop_path,
        community_rating,
        versions,
        created_at: "2026-11-29T00:00:00Z".to_string(),
        updated_at: "2026-11-29T00:00:00Z".to_string(),
    }
}

/// Resolves complete `Series` metadata by cascading through the 4-layer precedence model (`FR-MED-003`).
pub fn resolve_series_metadata(
    series_id: &str,
    dir_path: &str,
    nfo: Option<&NfoSeries>,
    sidecars: Option<&DiscoveredSidecars>,
) -> Series {
    let dir_name = Path::new(dir_path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(dir_path);

    // Title: NFO > Directory name sanitized
    let title = nfo
        .and_then(|n| n.title.clone())
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| {
            let sanitized = sanitize_title(dir_name);
            if let Some(paren_pos) = sanitized.rfind(" (") {
                if sanitized.ends_with(')') {
                    let year_candidate = &sanitized[paren_pos + 2..sanitized.len() - 1];
                    if year_candidate.len() == 4
                        && year_candidate.chars().all(|c| c.is_ascii_digit())
                    {
                        return sanitized[..paren_pos].trim().to_string();
                    }
                }
            }
            sanitized
        });

    let sort_title = nfo
        .and_then(|n| n.sort_title.clone())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| generate_sort_title(&title));

    let original_title = nfo.and_then(|n| n.original_title.clone());

    let first_aired_year = nfo
        .and_then(|n| n.year)
        .or_else(|| {
            nfo.and_then(|n| n.premiered.as_deref())
                .and_then(extract_year)
        })
        .or_else(|| extract_year(dir_name));

    let overview = nfo.and_then(|n| n.plot.clone());

    let status = nfo
        .and_then(|n| n.status.as_deref())
        .and_then(SeriesStatus::from_str_loose)
        .unwrap_or(SeriesStatus::Continuing);

    let content_rating = nfo
        .and_then(|n| n.content_rating.as_deref())
        .map(ContentRating::from_str_loose)
        .unwrap_or(ContentRating::NotRated);

    let genres = nfo
        .map(|n| {
            n.genres
                .iter()
                .filter_map(|g| Genre::from_str_loose(g))
                .collect()
        })
        .unwrap_or_default();

    let network = nfo.and_then(|n| n.network.clone());

    let poster_path = sidecars
        .and_then(|s| s.poster.as_ref())
        .map(|p| p.path.clone())
        .or_else(|| nfo.and_then(|n| n.poster_path.clone()));

    let backdrop_path = sidecars
        .and_then(|s| s.backdrop.as_ref())
        .map(|b| b.path.clone())
        .or_else(|| nfo.and_then(|n| n.backdrop_path.clone()));

    let community_rating = nfo.and_then(|n| n.community_rating);

    Series {
        id: series_id.to_string(),
        title,
        sort_title,
        original_title,
        first_aired_year,
        overview,
        status,
        content_rating,
        genres,
        network,
        poster_path,
        backdrop_path,
        community_rating,
        seasons: Vec::new(),
    }
}

/// Resolves complete `Episode` metadata by cascading through the 4-layer precedence model (`FR-MED-003`).
#[allow(clippy::too_many_arguments)]
pub fn resolve_episode_metadata(
    episode_id: &str,
    series_id: &str,
    file_id: &str,
    file_path: &str,
    host_id: &str,
    probe: Option<&MediaProbeResult>,
    nfo: Option<&NfoEpisode>,
    sidecars: Option<&DiscoveredSidecars>,
) -> Episode {
    let stem = extract_stem(file_path);

    // Season and Episode numbers: NFO > Filename regex > Fallback (1, 1)
    let (season_number, episode_number, absolute_number) = if let (Some(s), Some(e)) = (
        nfo.and_then(|n| n.season_number),
        nfo.and_then(|n| n.episode_number),
    ) {
        (s, e, None)
    } else if let Some((s, e, abs_num)) = parse_episode_numbers(stem) {
        (s, e, abs_num)
    } else {
        (1, 1, None)
    };

    // Title: NFO title > Probe tag > Filename fallback
    let title = nfo
        .and_then(|n| n.title.clone())
        .filter(|t| !t.trim().is_empty())
        .or_else(|| get_probe_tag(probe, &["title", "TITLE"]))
        .unwrap_or_else(|| format!("Episode {episode_number}"));

    let overview = nfo
        .and_then(|n| n.plot.clone())
        .or_else(|| get_probe_tag(probe, &["description", "comment", "synopsis"]));

    let air_date = nfo
        .and_then(|n| n.aired.clone())
        .or_else(|| get_probe_tag(probe, &["date", "aired"]));

    let duration_secs = probe
        .map(|p| p.container.duration_secs.round() as u32)
        .filter(|&d| d > 0)
        .or_else(|| nfo.and_then(|n| n.runtime_minutes).map(|m| m * 60))
        .unwrap_or(0);

    let thumbnail_path = sidecars
        .and_then(|s| s.thumbnail.as_ref())
        .map(|t| t.path.clone());

    let community_rating = nfo.and_then(|n| n.community_rating);

    // Versions
    let mut versions = Vec::new();
    if let Some(p) = probe {
        let version_id = format!("v-{}", blake3::hash(file_id.as_bytes()).to_hex());
        if let Some(mut mv) = p.to_media_version(&version_id, file_id, host_id, None) {
            let ext_subs = build_external_subtitle_summaries(sidecars, 1000);
            mv.subtitle_streams.extend(ext_subs);
            versions.push(mv);
        }
    }

    Episode {
        id: episode_id.to_string(),
        series_id: series_id.to_string(),
        season_number,
        episode_number,
        absolute_number,
        title,
        overview,
        air_date,
        duration_secs,
        thumbnail_path,
        community_rating,
        versions,
    }
}

/// Resolves complete `Track` (music) metadata by cascading through probe tags and sidecars (`FR-MED-003`).
pub fn resolve_track_metadata(
    track_id: &str,
    file_id: &str,
    file_path: &str,
    probe: Option<&MediaProbeResult>,
    sidecars: Option<&DiscoveredSidecars>,
) -> Track {
    let stem = extract_stem(file_path);

    // Title: Probe > Filename stem sanitized
    let title = get_probe_tag(probe, &["title", "TITLE"]).unwrap_or_else(|| sanitize_title(stem));

    // Artist: Probe artist
    let artist = get_probe_tag(probe, &["artist", "ARTIST", "albumartist", "ALBUMARTIST"])
        .unwrap_or_else(|| "Unknown Artist".to_string());

    let album_artist = get_probe_tag(probe, &["album_artist", "ALBUM_ARTIST", "albumartist"]);

    // Album: Probe album
    let album =
        get_probe_tag(probe, &["album", "ALBUM"]).unwrap_or_else(|| "Unknown Album".to_string());

    // Track number
    let track_number = get_probe_tag(probe, &["track", "TRACK"])
        .as_deref()
        .map(extract_track_or_disc_num)
        .unwrap_or(1);

    // Disc number
    let disc_number = get_probe_tag(probe, &["disc", "DISC"])
        .as_deref()
        .map(extract_track_or_disc_num)
        .unwrap_or(1);

    // Duration
    let duration_secs = probe
        .map(|p| p.container.duration_secs.round() as u32)
        .unwrap_or(0);

    // Release year
    let release_year =
        get_probe_tag(probe, &["date", "year", "DATE", "YEAR"]).and_then(|d| extract_year(&d));

    // Genres
    let genres = if let Some(tag_genre) = get_probe_tag(probe, &["genre", "GENRE"]) {
        tag_genre
            .split(['/', ',', ';'])
            .filter_map(Genre::from_str_loose)
            .collect()
    } else {
        Vec::new()
    };

    // Cover path from sidecar poster / cover
    let cover_path = sidecars
        .and_then(|s| s.poster.as_ref())
        .map(|p| p.path.clone());

    // Audio stream technical specs
    let default_audio = probe.and_then(|p| p.default_audio_stream());
    let bitrate_kbps = default_audio.and_then(|a| a.bitrate_kbps);
    let sample_rate_hz = default_audio.map(|a| a.sample_rate_hz);
    let channels = default_audio
        .map(|a| a.channels)
        .unwrap_or(AudioChannels::Stereo);

    Track {
        id: track_id.to_string(),
        file_id: file_id.to_string(),
        title,
        artist,
        album_artist,
        album,
        track_number,
        disc_number,
        duration_secs,
        release_year,
        genres,
        cover_path,
        bitrate_kbps,
        sample_rate_hz,
        channels,
    }
}
