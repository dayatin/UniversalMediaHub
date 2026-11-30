//! Sidecar asset scraper and subtitle discoverer (`FR-MED-003`, `FR-MED-006`).
//!
//! Discovers artwork (posters, fanart, thumbnails), NFO files, synchronized lyrics (.lrc),
//! and multi-language external subtitles (.srt, .vtt, .ass) residing alongside media files.

#![forbid(unsafe_code)]

use crate::error::Result;
use crate::taxonomy::SubtitleCodec;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Categorization of discovered sidecar files.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SidecarKind {
    /// Vertical poster artwork.
    Poster,
    /// Widescreen background / fanart artwork.
    Backdrop,
    /// Screen capture thumbnail.
    Thumbnail,
    /// NFO metadata document.
    Nfo,
    /// Synchronized music lyrics file (.lrc).
    Lyrics,
    /// External subtitle track (.srt, .vtt, .ass, etc.).
    Subtitle,
    /// Other auxiliary asset.
    Extra,
}

/// Generic sidecar asset associated with a media file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SidecarAsset {
    /// Relative or absolute path to the sidecar file.
    pub path: String,
    /// Filename of the sidecar.
    pub filename: String,
    /// Classified kind of sidecar asset.
    pub kind: SidecarKind,
}

/// Detailed external subtitle file with parsed language and track flags (`FR-MED-006`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SidecarSubtitle {
    /// Path to subtitle file.
    pub path: String,
    /// Subtitle filename.
    pub filename: String,
    /// Subtitle codec / format.
    pub codec: SubtitleCodec,
    /// Normalized ISO 639-2 three-letter language code (e.g. "eng", "spa", "fra").
    pub language: Option<String>,
    /// Optional title or track label (e.g. "Director's Commentary").
    pub title: Option<String>,
    /// Whether marked as forced narrative subtitle.
    pub is_forced: bool,
    /// Whether marked for Deaf and Hard of Hearing (SDH) / Closed Captions.
    pub is_sdh: bool,
    /// Whether marked as default track.
    pub is_default: bool,
}

/// Consolidated collection of all sidecars discovered for a given media file.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct DiscoveredSidecars {
    /// Primary poster image.
    pub poster: Option<SidecarAsset>,
    /// Primary background / fanart image.
    pub backdrop: Option<SidecarAsset>,
    /// Primary scene / episode thumbnail.
    pub thumbnail: Option<SidecarAsset>,
    /// Associated NFO metadata document.
    pub nfo: Option<SidecarAsset>,
    /// Associated synchronized lyrics file (.lrc).
    pub lyrics: Option<SidecarAsset>,
    /// Discovered external subtitle files.
    pub subtitles: Vec<SidecarSubtitle>,
    /// Auxiliary files (trailers, extra art, samples).
    pub extras: Vec<SidecarAsset>,
}

// ---------------------------------------------------------------------------
// ISO 639 Language Code Normalization
// ---------------------------------------------------------------------------

/// Normalizes 2-letter (ISO 639-1) or 3-letter (ISO 639-2/3) codes into standard ISO 639-2 three-letter codes.
pub fn normalize_language_code(raw: &str) -> Option<String> {
    let clean = raw.trim().to_lowercase();
    let s = clean.as_str();

    let code = match s {
        "en" | "eng" => "eng",
        "es" | "spa" => "spa",
        "fr" | "fra" | "fre" => "fra",
        "de" | "deu" | "ger" => "deu",
        "it" | "ita" => "ita",
        "pt" | "por" => "por",
        "ja" | "jpn" => "jpn",
        "ko" | "kor" => "kor",
        "zh" | "chi" | "zho" => "zho",
        "ru" | "rus" => "rus",
        "ar" | "ara" => "ara",
        "hi" | "hin" => "hin",
        "nl" | "nld" | "dut" => "nld",
        "sv" | "swe" => "swe",
        "no" | "nor" | "nob" | "nno" => "nor",
        "da" | "dan" => "dan",
        "fi" | "fin" => "fin",
        "pl" | "pol" => "pol",
        "tr" | "tur" => "tur",
        "el" | "ell" | "gre" => "ell",
        "he" | "heb" => "heb",
        "cs" | "ces" | "cze" => "ces",
        "hu" | "hun" => "hun",
        "ro" | "ron" | "rum" => "ron",
        "uk" | "ukr" => "ukr",
        "vi" | "vie" => "vie",
        "th" | "tha" => "tha",
        "id" | "ind" => "ind",
        "fa" | "fas" | "per" => "fas",
        "ca" | "cat" => "cat",
        "bg" | "bul" => "bul",
        "hr" | "hrv" => "hrv",
        "sr" | "srp" => "srp",
        "sk" | "slk" | "slo" => "slk",
        "sl" | "slv" => "slv",
        "lt" | "lit" => "lit",
        "lv" | "lav" => "lav",
        "et" | "est" => "est",
        "is" | "isl" | "ice" => "isl",
        "ga" | "gle" => "gle",
        "cy" | "cym" | "wel" => "cym",
        _ => {
            // If already a valid 3-letter ASCII alphabetic code, accept it
            if s.len() == 3 && s.chars().all(|c| c.is_ascii_alphabetic()) {
                return Some(s.to_string());
            }
            return None;
        }
    };

    Some(code.to_string())
}

// ---------------------------------------------------------------------------
// Subtitle Filename Parsing
// ---------------------------------------------------------------------------

const SUBTITLE_EXTENSIONS: &[&str] = &["srt", "vtt", "ass", "ssa", "sub", "idx"];
const IMAGE_EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "webp"];

/// Parses candidate subtitle filename against media file stem.
///
/// Handles patterns:
/// - `<stem>.<lang>.<ext>` (e.g. `Matrix.en.srt`)
/// - `<stem>.<lang>.forced.<ext>` (e.g. `Matrix.spa.forced.srt`)
/// - `<stem>.<lang>.sdh.<ext>` (e.g. `Matrix.en.sdh.vtt`)
/// - `<stem>.<title>.<lang>.<ext>` (e.g. `Matrix.Commentary.en.srt`)
/// - `<stem>.<ext>` (e.g. `Matrix.srt`)
/// - Standalone `<lang>.<ext>` or `<lang>.forced.<ext>` (e.g. `en.srt`)
pub fn parse_subtitle_filename(media_stem: &str, candidate_path: &str) -> Option<SidecarSubtitle> {
    let filename = Path::new(candidate_path).file_name()?.to_str()?;

    let (stem, ext) = split_stem_and_ext(filename)?;
    if !SUBTITLE_EXTENSIONS.contains(&ext.to_lowercase().as_str()) {
        return None;
    }

    let codec = SubtitleCodec::from_str_loose(ext);

    let clean_media_stem = media_stem.trim().to_lowercase();
    let clean_stem = stem.to_lowercase();

    // Check relationship with media stem
    let suffix = if clean_stem == clean_media_stem {
        // Exact stem match: Matrix.mkv -> Matrix.srt
        ""
    } else if clean_stem.starts_with(&clean_media_stem) {
        // Starts with media stem: Matrix.1999.en.forced.srt -> suffix is ".en.forced" or "-en-forced"
        &stem[media_stem.len()..]
    } else {
        // Check if candidate is a standalone language file: "en.srt", "eng.forced.srt"
        // Only accept if stem consists purely of language/modifier tokens
        let parts: Vec<&str> = stem
            .split(['.', '-', '_'])
            .filter(|p| !p.is_empty())
            .collect();
        let all_tokens_valid = !parts.is_empty()
            && parts.iter().all(|&p| {
                let low = p.to_lowercase();
                normalize_language_code(&low).is_some()
                    || matches!(
                        low.as_str(),
                        "forced" | "sdh" | "cc" | "default" | "subtitles"
                    )
            });
        if all_tokens_valid {
            stem
        } else {
            return None;
        }
    };

    // Parse tokens from suffix
    let raw_tokens: Vec<&str> = suffix
        .split(['.', '-', '_'])
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();

    let mut language: Option<String> = None;
    let mut is_forced = false;
    let mut is_sdh = false;
    let mut is_default = false;
    let mut title_parts = Vec::new();

    for token in raw_tokens {
        let low = token.to_lowercase();
        match low.as_str() {
            "forced" => is_forced = true,
            "sdh" | "cc" => is_sdh = true,
            "default" => is_default = true,
            _ => {
                if language.is_none() {
                    if let Some(norm) = normalize_language_code(&low) {
                        language = Some(norm);
                        continue;
                    }
                }
                title_parts.push(token);
            }
        }
    }

    let title = if title_parts.is_empty() {
        None
    } else {
        Some(title_parts.join(" "))
    };

    Some(SidecarSubtitle {
        path: candidate_path.to_string(),
        filename: filename.to_string(),
        codec,
        language,
        title,
        is_forced,
        is_sdh,
        is_default,
    })
}

fn split_stem_and_ext(filename: &str) -> Option<(&str, &str)> {
    let dot_idx = filename.rfind('.')?;
    if dot_idx == 0 || dot_idx == filename.len() - 1 {
        return None;
    }
    Some((&filename[..dot_idx], &filename[dot_idx + 1..]))
}

// ---------------------------------------------------------------------------
// Sidecar Discovery Engine
// ---------------------------------------------------------------------------

/// Scans a list of sibling filenames in the same directory for sidecars of a media file.
///
/// Pure and deterministic: works on filenames/paths without performing disk I/O.
pub fn scan_sidecars_from_entries(
    media_filename: &str,
    sibling_entries: &[&str],
) -> DiscoveredSidecars {
    let (media_stem, _) = split_stem_and_ext(media_filename).unwrap_or((media_filename, ""));
    let clean_media_stem = media_stem.trim().to_lowercase();

    let mut direct_poster: Option<SidecarAsset> = None;
    let mut generic_poster: Option<SidecarAsset> = None;

    let mut direct_backdrop: Option<SidecarAsset> = None;
    let mut generic_backdrop: Option<SidecarAsset> = None;

    let mut direct_thumb: Option<SidecarAsset> = None;

    let mut direct_nfo: Option<SidecarAsset> = None;
    let mut generic_nfo: Option<SidecarAsset> = None;

    let mut direct_lyrics: Option<SidecarAsset> = None;
    let mut generic_lyrics: Option<SidecarAsset> = None;

    let mut subtitles: Vec<SidecarSubtitle> = Vec::new();
    let mut extras: Vec<SidecarAsset> = Vec::new();

    for &entry in sibling_entries {
        let entry_clean = entry.trim();
        if entry_clean.is_empty() || entry_clean == media_filename {
            continue;
        }

        let fname = Path::new(entry_clean)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(entry_clean);

        let (stem, ext) = match split_stem_and_ext(fname) {
            Some(pair) => pair,
            None => continue,
        };

        let low_stem = stem.to_lowercase();
        let low_ext = ext.to_lowercase();

        // 1. Subtitles (.srt, .vtt, .ass, .ssa, .sub, .idx)
        if SUBTITLE_EXTENSIONS.contains(&low_ext.as_str()) {
            if let Some(sub) = parse_subtitle_filename(media_stem, entry_clean) {
                subtitles.push(sub);
            }
            continue;
        }

        // 2. NFO files (.nfo)
        if low_ext == "nfo" {
            let asset = SidecarAsset {
                path: entry_clean.to_string(),
                filename: fname.to_string(),
                kind: SidecarKind::Nfo,
            };
            if low_stem == clean_media_stem {
                direct_nfo = Some(asset);
            } else if matches!(low_stem.as_str(), "movie" | "tvshow" | "show")
                || (direct_nfo.is_none() && generic_nfo.is_none())
            {
                generic_nfo = Some(asset);
            }
            continue;
        }

        // 3. Lyrics (.lrc)
        if low_ext == "lrc" {
            let asset = SidecarAsset {
                path: entry_clean.to_string(),
                filename: fname.to_string(),
                kind: SidecarKind::Lyrics,
            };
            if low_stem == clean_media_stem {
                direct_lyrics = Some(asset);
            } else if low_stem == "lyrics" {
                generic_lyrics = Some(asset);
            }
            continue;
        }

        // 4. Image artwork (posters, backdrops, thumbnails)
        if IMAGE_EXTENSIONS.contains(&low_ext.as_str()) {
            // Direct matches tied to media stem
            if low_stem == format!("{}-poster", clean_media_stem)
                || low_stem == format!("{}.poster", clean_media_stem)
                || low_stem == format!("{}-cover", clean_media_stem)
                || low_stem == format!("{}.cover", clean_media_stem)
            {
                direct_poster = Some(SidecarAsset {
                    path: entry_clean.to_string(),
                    filename: fname.to_string(),
                    kind: SidecarKind::Poster,
                });
                continue;
            }

            if low_stem == format!("{}-fanart", clean_media_stem)
                || low_stem == format!("{}.fanart", clean_media_stem)
                || low_stem == format!("{}-backdrop", clean_media_stem)
                || low_stem == format!("{}.backdrop", clean_media_stem)
                || low_stem == format!("{}-background", clean_media_stem)
            {
                direct_backdrop = Some(SidecarAsset {
                    path: entry_clean.to_string(),
                    filename: fname.to_string(),
                    kind: SidecarKind::Backdrop,
                });
                continue;
            }

            if low_stem == format!("{}-thumb", clean_media_stem)
                || low_stem == format!("{}.thumb", clean_media_stem)
                || low_stem == clean_media_stem
            {
                direct_thumb = Some(SidecarAsset {
                    path: entry_clean.to_string(),
                    filename: fname.to_string(),
                    kind: SidecarKind::Thumbnail,
                });
                continue;
            }

            // Generic folder-level artwork
            if matches!(
                low_stem.as_str(),
                "poster" | "cover" | "folder" | "front" | "default"
            ) {
                generic_poster = Some(SidecarAsset {
                    path: entry_clean.to_string(),
                    filename: fname.to_string(),
                    kind: SidecarKind::Poster,
                });
                continue;
            }

            if matches!(
                low_stem.as_str(),
                "fanart" | "backdrop" | "background" | "art"
            ) {
                generic_backdrop = Some(SidecarAsset {
                    path: entry_clean.to_string(),
                    filename: fname.to_string(),
                    kind: SidecarKind::Backdrop,
                });
                continue;
            }

            if matches!(low_stem.as_str(), "thumb" | "landscape") {
                if direct_thumb.is_none() {
                    direct_thumb = Some(SidecarAsset {
                        path: entry_clean.to_string(),
                        filename: fname.to_string(),
                        kind: SidecarKind::Thumbnail,
                    });
                }
                continue;
            }

            // Other images classified as extras
            extras.push(SidecarAsset {
                path: entry_clean.to_string(),
                filename: fname.to_string(),
                kind: SidecarKind::Extra,
            });
        }
    }

    DiscoveredSidecars {
        poster: direct_poster.or(generic_poster),
        backdrop: direct_backdrop.or(generic_backdrop),
        thumbnail: direct_thumb,
        nfo: direct_nfo.or(generic_nfo),
        lyrics: direct_lyrics.or(generic_lyrics),
        subtitles,
        extras,
    }
}

/// Asynchronously scans the directory containing `media_file_path` on the local filesystem.
pub async fn scan_directory_sidecars(media_file_path: &Path) -> Result<DiscoveredSidecars> {
    let parent_dir = media_file_path.parent().unwrap_or_else(|| Path::new("."));

    let filename = media_file_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();

    let mut entries = Vec::new();
    let mut dir = tokio::fs::read_dir(parent_dir).await?;

    while let Some(entry) = dir.next_entry().await? {
        if let Some(entry_name) = entry.file_name().to_str() {
            entries.push(entry.path().to_string_lossy().to_string());
            let _ = entry_name;
        }
    }

    let entry_slices: Vec<&str> = entries.iter().map(|s| s.as_str()).collect();
    Ok(scan_sidecars_from_entries(filename, &entry_slices))
}
