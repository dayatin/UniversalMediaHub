//! Comprehensive domain models for Movies, Series, Music, Photos, Personal Videos, and Books.
//!
//! Governed by: FR-MED-001, FR-MED-002, FR-MED-005, ADR-006, UMH-ARCH-BASELINE-V1.0

#![forbid(unsafe_code)]

use crate::taxonomy::{
    AudioChannels, AudioCodec, BookFormat, ContentRating, Genre, HdrFormat, ResolutionLabel,
    SeriesStatus, SubtitleCodec,
};
use serde::{Deserialize, Serialize};

/// High-level media domain classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MediaDomain {
    /// Feature films.
    Movie,
    /// Television and episodic series.
    Series,
    /// Music tracks and albums.
    Music,
    /// Personal photos and images.
    Photo,
    /// Personal home recordings.
    HomeVideo,
    /// Electronic books and publications.
    Book,
}

impl MediaDomain {
    /// String representation for display and APIs.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Movie => "Movie",
            Self::Series => "Series",
            Self::Music => "Music",
            Self::Photo => "Photo",
            Self::HomeVideo => "HomeVideo",
            Self::Book => "Book",
        }
    }

    /// Database string matching schema `media_items.media_type`.
    pub fn to_db_string(&self) -> &'static str {
        match self {
            Self::Movie => "Movie",
            Self::Series => "Episode",
            Self::Music => "Track",
            Self::Photo => "Photo",
            Self::HomeVideo => "Movie",
            Self::Book => "Book",
        }
    }

    /// Case-insensitive parsing of media domains.
    pub fn from_str_loose(s: &str) -> Option<Self> {
        let clean = s.trim().to_lowercase().replace(['-', '_', ' '], "");
        match clean.as_str() {
            "movie" | "film" | "movies" => Some(Self::Movie),
            "series" | "tv" | "show" | "shows" | "television" | "episode" => Some(Self::Series),
            "music" | "audio" | "song" | "track" => Some(Self::Music),
            "photo" | "photos" | "picture" | "image" => Some(Self::Photo),
            "homevideo" | "personalvideo" | "video" | "videos" => Some(Self::HomeVideo),
            "book" | "books" | "ebook" | "comic" => Some(Self::Book),
            _ => None,
        }
    }

    /// Supported container file extensions for this domain.
    pub fn supported_extensions(&self) -> &'static [&'static str] {
        match self {
            Self::Movie | Self::Series | Self::HomeVideo => &[
                "mkv", "mp4", "m4v", "mov", "avi", "webm", "ts", "m2ts", "wmv", "flv", "3gp",
            ],
            Self::Music => &[
                "flac", "mp3", "m4a", "aac", "ogg", "opus", "wav", "aiff", "wv", "alac",
            ],
            Self::Photo => &[
                "jpg", "jpeg", "png", "webp", "heic", "heif", "avif", "gif", "tiff", "tif", "cr2",
                "cr3", "nef", "arw", "dng",
            ],
            Self::Book => &["epub", "pdf", "cbz", "cbr", "mobi"],
        }
    }

    /// Classifies file extension into likely media domain.
    pub fn classify_extension(ext: &str) -> Option<Self> {
        let clean = ext.trim_start_matches('.').to_lowercase();
        let ext_str = clean.as_str();

        if [
            "flac", "mp3", "m4a", "aac", "ogg", "opus", "wav", "aiff", "wv", "alac",
        ]
        .contains(&ext_str)
        {
            Some(Self::Music)
        } else if [
            "jpg", "jpeg", "png", "webp", "heic", "heif", "avif", "gif", "tiff", "tif", "cr2",
            "cr3", "nef", "arw", "dng",
        ]
        .contains(&ext_str)
        {
            Some(Self::Photo)
        } else if ["epub", "pdf", "cbz", "cbr", "mobi"].contains(&ext_str) {
            Some(Self::Book)
        } else if [
            "mkv", "mp4", "m4v", "mov", "avi", "webm", "ts", "m2ts", "wmv", "flv", "3gp",
        ]
        .contains(&ext_str)
        {
            // Video containers default to Movie (catalog scanner refines to Series or HomeVideo via path heuristics)
            Some(Self::Movie)
        } else {
            None
        }
    }
}

/// Actor or crew member metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CastMember {
    /// Real name of the actor/performer.
    pub name: String,
    /// Character name in the production.
    pub character: String,
    /// Billed order (0 = lead).
    pub order: u32,
    /// Optional local or cached portrait image path.
    pub photo_path: Option<String>,
}

/// Summary of an audio stream embedded in a media container.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioStreamSummary {
    /// 0-indexed stream index in container.
    pub stream_index: u32,
    /// Detected audio codec.
    pub codec: AudioCodec,
    /// Channel layout.
    pub channels: AudioChannels,
    /// ISO 639-2 language code (e.g. "eng", "spa", "jpn").
    pub language: Option<String>,
    /// Stream title or track label.
    pub title: Option<String>,
    /// Audio bitrate in kbps.
    pub bitrate_kbps: Option<u32>,
    /// Sampling rate in Hz.
    pub sample_rate_hz: Option<u32>,
    /// Whether marked as default stream.
    pub is_default: bool,
}

/// Summary of a subtitle stream embedded or sidecar in a media container.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubtitleStreamSummary {
    /// Stream index in container (or synthetic index for external sidecar).
    pub stream_index: u32,
    /// Subtitle codec format.
    pub codec: SubtitleCodec,
    /// ISO 639-2 language code.
    pub language: Option<String>,
    /// Stream title (e.g. "Director's Commentary").
    pub title: Option<String>,
    /// Whether marked as default subtitle.
    pub is_default: bool,
    /// Whether marked as forced narrative subtitle.
    pub is_forced: bool,
    /// Whether marked for Deaf and Hard of Hearing (SDH).
    pub is_sdh: bool,
    /// Whether stream is external sidecar file (.srt, .vtt) rather than embedded.
    pub is_external: bool,
    /// Path if external sidecar.
    pub external_path: Option<String>,
}

/// Technical stream variant of a media item across storage hosts (`FR-MED-005`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaVersion {
    /// Unique identifier for this version record.
    pub version_id: String,
    /// Reference to underlying catalog `file_id`.
    pub file_id: String,
    /// Enrolled Storage Host Node ID hosting this file.
    pub host_id: String,
    /// Resolution categorization.
    pub resolution: ResolutionLabel,
    /// Exact video frame width in pixels.
    pub width: u32,
    /// Exact video frame height in pixels.
    pub height: u32,
    /// Video codec string (e.g. "hevc", "h264", "av1", "vp9").
    pub video_codec: String,
    /// Overall stream bitrate in kbps.
    pub bitrate_kbps: u32,
    /// HDR color formatting profile.
    pub hdr: HdrFormat,
    /// Video frame rate (e.g. 23.976, 24.0, 59.94, 60.0).
    pub frame_rate: f32,
    /// Available audio streams.
    pub audio_streams: Vec<AudioStreamSummary>,
    /// Available subtitle streams.
    pub subtitle_streams: Vec<SubtitleStreamSummary>,
    /// Optional edition tag (e.g. "Director's Cut", "Extended Edition").
    pub edition: Option<String>,
}

/// Movie feature film domain entity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Movie {
    /// Unique media ID.
    pub id: String,
    /// Primary backing file ID.
    pub file_id: String,
    /// Standard title.
    pub title: String,
    /// Normalized title for alphabetical sorting (leading articles stripped).
    pub sort_title: String,
    /// Original language title if foreign production.
    pub original_title: Option<String>,
    /// Production release year.
    pub release_year: Option<i32>,
    /// Runtime duration in seconds.
    pub duration_secs: u32,
    /// Plot synopsis.
    pub overview: Option<String>,
    /// Marketing tagline.
    pub tagline: Option<String>,
    /// Content rating for parental controls.
    pub content_rating: ContentRating,
    /// Assigned genres.
    pub genres: Vec<Genre>,
    /// Studio or distributor.
    pub studio: Option<String>,
    /// Directorial credits.
    pub directors: Vec<String>,
    /// Writing credits.
    pub writers: Vec<String>,
    /// Billed cast members.
    pub cast: Vec<CastMember>,
    /// Relative path to primary poster artwork.
    pub poster_path: Option<String>,
    /// Relative path to background backdrop artwork.
    pub backdrop_path: Option<String>,
    /// Community rating (0.0 to 10.0 scale).
    pub community_rating: Option<f32>,
    /// All technical versions available across storage hosts (`FR-MED-005`).
    pub versions: Vec<MediaVersion>,
    /// Created timestamp.
    pub created_at: String,
    /// Updated timestamp.
    pub updated_at: String,
}

/// Episodic television series domain entity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Series {
    /// Unique series ID.
    pub id: String,
    /// Series title.
    pub title: String,
    /// Normalized sort title.
    pub sort_title: String,
    /// Original title.
    pub original_title: Option<String>,
    /// First broadcast year.
    pub first_aired_year: Option<i32>,
    /// Series overview.
    pub overview: Option<String>,
    /// Airing status.
    pub status: SeriesStatus,
    /// Content rating ceiling.
    pub content_rating: ContentRating,
    /// Assigned genres.
    pub genres: Vec<Genre>,
    /// Broadcast network or streaming platform.
    pub network: Option<String>,
    /// Relative path to poster artwork.
    pub poster_path: Option<String>,
    /// Relative path to backdrop artwork.
    pub backdrop_path: Option<String>,
    /// Community rating (0.0 to 10.0).
    pub community_rating: Option<f32>,
    /// Seasons belonging to this series.
    pub seasons: Vec<Season>,
}

/// Television season entity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Season {
    /// Unique season ID.
    pub id: String,
    /// Parent series ID.
    pub series_id: String,
    /// Season number (0 = Specials).
    pub season_number: u32,
    /// Season title (e.g. "Season 1" or "Specials").
    pub title: Option<String>,
    /// Season overview.
    pub overview: Option<String>,
    /// Season poster artwork path.
    pub poster_path: Option<String>,
    /// Episodes belonging to this season.
    pub episodes: Vec<Episode>,
}

/// Television episode entity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Episode {
    /// Unique episode ID.
    pub id: String,
    /// Parent series ID.
    pub series_id: String,
    /// Season number.
    pub season_number: u32,
    /// Episode index within season.
    pub episode_number: u32,
    /// Optional absolute episode index (standard for anime).
    pub absolute_number: Option<u32>,
    /// Episode title.
    pub title: String,
    /// Episode plot summary.
    pub overview: Option<String>,
    /// Broadcast air date string (YYYY-MM-DD).
    pub air_date: Option<String>,
    /// Runtime in seconds.
    pub duration_secs: u32,
    /// Episode screen-capture thumbnail path.
    pub thumbnail_path: Option<String>,
    /// Community rating (0.0 to 10.0).
    pub community_rating: Option<f32>,
    /// Technical versions available across storage hosts.
    pub versions: Vec<MediaVersion>,
}

/// Music audio track entity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Track {
    /// Unique track ID.
    pub id: String,
    /// Backing catalog file ID.
    pub file_id: String,
    /// Track title.
    pub title: String,
    /// Track performing artist.
    pub artist: String,
    /// Album artist (e.g. "Various Artists" for compilations).
    pub album_artist: Option<String>,
    /// Album title.
    pub album: String,
    /// Track position in disc.
    pub track_number: u32,
    /// Disc number (default: 1).
    pub disc_number: u32,
    /// Track runtime in seconds.
    pub duration_secs: u32,
    /// Album release year.
    pub release_year: Option<i32>,
    /// Music genres.
    pub genres: Vec<Genre>,
    /// Album cover artwork path.
    pub cover_path: Option<String>,
    /// Audio bitrate in kbps.
    pub bitrate_kbps: Option<u32>,
    /// Audio sampling rate in Hz.
    pub sample_rate_hz: Option<u32>,
    /// Audio channel layout.
    pub channels: AudioChannels,
}

/// Personal photograph entity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Photo {
    /// Unique photo ID.
    pub id: String,
    /// Backing file ID.
    pub file_id: String,
    /// Filename or photo title.
    pub title: String,
    /// Timestamp when photograph was captured (ISO 8601).
    pub date_taken: Option<String>,
    /// Image pixel width.
    pub width: u32,
    /// Image pixel height.
    pub height: u32,
    /// EXIF orientation tag (1..8).
    pub orientation: Option<u16>,
    /// Camera manufacturer.
    pub camera_make: Option<String>,
    /// Camera model.
    pub camera_model: Option<String>,
    /// Lens model.
    pub lens_model: Option<String>,
    /// ISO film speed rating.
    pub iso: Option<u32>,
    /// Exposure shutter time in seconds.
    pub exposure_time_sec: Option<f64>,
    /// Lens aperture f-number.
    pub f_number: Option<f32>,
    /// Focal length in mm.
    pub focal_length_mm: Option<f32>,
    /// Whether EXIF contains GPS coordinates.
    pub has_gps: bool,
    /// Optional decimal WGS84 latitude extracted from EXIF GPS tags.
    #[serde(default)]
    pub gps_latitude: Option<f64>,
    /// Optional decimal WGS84 longitude extracted from EXIF GPS tags.
    #[serde(default)]
    pub gps_longitude: Option<f64>,
    /// Optional altitude in meters extracted from EXIF GPS tags.
    #[serde(default)]
    pub gps_altitude_m: Option<f32>,
    /// Pre-rendered thumbnail path.
    pub thumbnail_path: Option<String>,
}

/// Personal home video recording entity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PersonalVideo {
    /// Unique video ID.
    pub id: String,
    /// Backing file ID.
    pub file_id: String,
    /// Title or filename.
    pub title: String,
    /// Recording date timestamp.
    pub recorded_at: Option<String>,
    /// Runtime duration in seconds.
    pub duration_secs: u32,
    /// Frame width.
    pub width: u32,
    /// Frame height.
    pub height: u32,
    /// Video frame rate.
    pub frame_rate: Option<f32>,
    /// Camera make.
    pub camera_make: Option<String>,
    /// Camera model.
    pub camera_model: Option<String>,
    /// Thumbnail image path.
    pub thumbnail_path: Option<String>,
}

/// Electronic book or comic publication entity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Book {
    /// Unique book ID.
    pub id: String,
    /// Backing file ID.
    pub file_id: String,
    /// Book title.
    pub title: String,
    /// Authors / creators.
    pub authors: Vec<String>,
    /// Publisher name.
    pub publisher: Option<String>,
    /// Published year.
    pub published_year: Option<i32>,
    /// Total page count.
    pub page_count: Option<u32>,
    /// Cover artwork path.
    pub cover_path: Option<String>,
    /// International Standard Book Number (ISBN).
    pub isbn: Option<String>,
    /// Electronic publication format.
    pub format: BookFormat,
    /// Assigned book genres.
    pub genres: Vec<Genre>,
}
