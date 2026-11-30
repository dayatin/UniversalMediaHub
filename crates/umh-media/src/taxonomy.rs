//! Multi-genre taxonomies, content ratings, resolution tiers, and codec definitions.
//!
//! Governed by: FR-MED-001, FR-MED-002, FR-MED-006, FR-IAM-003, UMH-ARCH-BASELINE-V1.0

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use std::fmt;

/// Standardized media genres across Movies, Series, Music, and Books.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Genre {
    // --- Film & Television Genres ---
    /// Action.
    Action,
    /// Adventure.
    Adventure,
    /// Animation / Animated.
    Animation,
    /// Anime.
    Anime,
    /// Comedy.
    Comedy,
    /// Crime.
    Crime,
    /// Documentary.
    Documentary,
    /// Drama.
    Drama,
    /// Family / Kids.
    Family,
    /// Fantasy.
    Fantasy,
    /// History / Historical.
    History,
    /// Horror.
    Horror,
    /// Music / Musical.
    Musical,
    /// Mystery.
    Mystery,
    /// Romance / Romantic.
    Romance,
    /// Science Fiction.
    SciFi,
    /// Thriller / Suspense.
    Thriller,
    /// War / Military.
    War,
    /// Western.
    Western,
    /// Reality Television.
    Reality,
    /// News & Journalism.
    News,

    // --- Music Genres ---
    /// Rock.
    Rock,
    /// Pop.
    Pop,
    /// Classical.
    Classical,
    /// Jazz.
    Jazz,
    /// Electronic / EDM.
    Electronic,
    /// Hip-Hop / Rap.
    HipHop,
    /// R&B / Soul.
    RnB,
    /// Metal / Hard Rock.
    Metal,
    /// Folk / Acoustic.
    Folk,
    /// Ambient / Chill.
    Ambient,
    /// Blues.
    Blues,
    /// Country.
    Country,
    /// Original Soundtrack.
    Soundtrack,

    // --- Books & Publications ---
    /// Fiction literature.
    Fiction,
    /// Non-fiction literature.
    NonFiction,
    /// Biography / Memoir.
    Biography,
    /// Science & Technology.
    Science,
    /// Comic books / Graphic novels.
    Comics,
    /// Manga.
    Manga,
}

impl Genre {
    /// Canonical human-readable display name.
    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Action => "Action",
            Self::Adventure => "Adventure",
            Self::Animation => "Animation",
            Self::Anime => "Anime",
            Self::Comedy => "Comedy",
            Self::Crime => "Crime",
            Self::Documentary => "Documentary",
            Self::Drama => "Drama",
            Self::Family => "Family",
            Self::Fantasy => "Fantasy",
            Self::History => "History",
            Self::Horror => "Horror",
            Self::Musical => "Music & Musical",
            Self::Mystery => "Mystery",
            Self::Romance => "Romance",
            Self::SciFi => "Sci-Fi",
            Self::Thriller => "Thriller",
            Self::War => "War",
            Self::Western => "Western",
            Self::Reality => "Reality",
            Self::News => "News",
            Self::Rock => "Rock",
            Self::Pop => "Pop",
            Self::Classical => "Classical",
            Self::Jazz => "Jazz",
            Self::Electronic => "Electronic",
            Self::HipHop => "Hip-Hop",
            Self::RnB => "R&B",
            Self::Metal => "Metal",
            Self::Folk => "Folk",
            Self::Ambient => "Ambient",
            Self::Blues => "Blues",
            Self::Country => "Country",
            Self::Soundtrack => "Soundtrack",
            Self::Fiction => "Fiction",
            Self::NonFiction => "Non-Fiction",
            Self::Biography => "Biography",
            Self::Science => "Science",
            Self::Comics => "Comics",
            Self::Manga => "Manga",
        }
    }

    /// Case-insensitive, punctuation-tolerant parsing of genre names.
    pub fn from_str_loose(s: &str) -> Option<Self> {
        let clean = s.trim().to_lowercase().replace(['-', '_', ' '], "");
        match clean.as_str() {
            "action" => Some(Self::Action),
            "adventure" => Some(Self::Adventure),
            "animation" | "animated" => Some(Self::Animation),
            "anime" => Some(Self::Anime),
            "comedy" => Some(Self::Comedy),
            "crime" => Some(Self::Crime),
            "documentary" | "doc" => Some(Self::Documentary),
            "drama" => Some(Self::Drama),
            "family" | "kids" | "children" => Some(Self::Family),
            "fantasy" => Some(Self::Fantasy),
            "history" | "historical" => Some(Self::History),
            "horror" => Some(Self::Horror),
            "musical" | "music" => Some(Self::Musical),
            "mystery" => Some(Self::Mystery),
            "romance" | "romantic" => Some(Self::Romance),
            "scifi" | "sciencefiction" => Some(Self::SciFi),
            "thriller" | "suspense" => Some(Self::Thriller),
            "war" | "military" => Some(Self::War),
            "western" => Some(Self::Western),
            "reality" | "realitytv" => Some(Self::Reality),
            "news" => Some(Self::News),
            "rock" => Some(Self::Rock),
            "pop" => Some(Self::Pop),
            "classical" => Some(Self::Classical),
            "jazz" => Some(Self::Jazz),
            "electronic" | "edm" | "techno" | "house" => Some(Self::Electronic),
            "hiphop" | "rap" => Some(Self::HipHop),
            "rnb" | "randb" | "soul" => Some(Self::RnB),
            "metal" | "heavy" | "hardrock" => Some(Self::Metal),
            "folk" | "acoustic" => Some(Self::Folk),
            "ambient" | "chill" => Some(Self::Ambient),
            "blues" => Some(Self::Blues),
            "country" => Some(Self::Country),
            "soundtrack" | "ost" | "score" => Some(Self::Soundtrack),
            "fiction" => Some(Self::Fiction),
            "nonfiction" => Some(Self::NonFiction),
            "biography" | "memoir" => Some(Self::Biography),
            "science" => Some(Self::Science),
            "comics" | "comic" | "graphicnovel" => Some(Self::Comics),
            "manga" => Some(Self::Manga),
            _ => None,
        }
    }
}

impl fmt::Display for Genre {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.display_name())
    }
}

/// Standardized content rating codes enforcing parental controls (`FR-IAM-003`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ContentRating {
    /// MPAA G — General Audiences (All ages).
    G,
    /// MPAA PG — Parental Guidance Suggested.
    PG,
    /// MPAA PG-13 — Parents Strongly Cautioned (13+).
    PG13,
    /// MPAA R — Restricted (17+ without parent).
    R,
    /// MPAA NC-17 — Adults Only (18+).
    NC17,
    /// TV-Y — All Children.
    TVY,
    /// TV-Y7 — Directed to Older Children (7+).
    TVY7,
    /// TV-G — General Audience.
    TVG,
    /// TV-PG — Parental Guidance Suggested.
    TVPG,
    /// TV-14 — Parents Strongly Cautioned (14+).
    TV14,
    /// TV-MA — Mature Audience Only (18+).
    TVMA,
    /// Unrated or missing rating.
    NotRated,
}

impl ContentRating {
    /// Recommended minimum age in years for this rating.
    pub fn recommended_min_age(&self) -> u8 {
        match self {
            Self::G | Self::TVY | Self::TVG => 0,
            Self::PG | Self::TVY7 => 7,
            Self::TVPG => 10,
            Self::PG13 => 13,
            Self::TV14 => 14,
            Self::R => 17,
            Self::NC17 | Self::TVMA => 18,
            Self::NotRated => 0,
        }
    }

    /// Evaluates if content is appropriate for a profile with the specified maximum age ceiling.
    pub fn is_allowed_for_age(&self, max_age: u8) -> bool {
        self.recommended_min_age() <= max_age
    }

    /// Parses content rating from standard codes.
    pub fn from_code(code: &str) -> Self {
        let clean = code.trim().to_uppercase().replace(['-', ' '], "");
        match clean.as_str() {
            "G" => Self::G,
            "PG" => Self::PG,
            "PG13" => Self::PG13,
            "R" => Self::R,
            "NC17" => Self::NC17,
            "TVY" => Self::TVY,
            "TVY7" => Self::TVY7,
            "TVG" => Self::TVG,
            "TVPG" => Self::TVPG,
            "TV14" => Self::TV14,
            "TVMA" => Self::TVMA,
            _ => Self::NotRated,
        }
    }

    /// Parses content rating loosely from NFO strings or embedded container tags.
    pub fn from_str_loose(s: &str) -> Self {
        let clean = s.trim().to_uppercase();
        let stripped = clean
            .trim_start_matches("RATED ")
            .trim_start_matches("MPAA:")
            .trim_start_matches("MPAA ")
            .trim_start_matches("TV:")
            .trim();
        Self::from_code(stripped)
    }

    /// Display string representation.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::G => "G",
            Self::PG => "PG",
            Self::PG13 => "PG-13",
            Self::R => "R",
            Self::NC17 => "NC-17",
            Self::TVY => "TV-Y",
            Self::TVY7 => "TV-Y7",
            Self::TVG => "TV-G",
            Self::TVPG => "TV-PG",
            Self::TV14 => "TV-14",
            Self::TVMA => "TV-MA",
            Self::NotRated => "NR",
        }
    }
}

impl fmt::Display for ContentRating {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Standardized video resolution tiers, ordered by quality.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ResolutionLabel {
    /// 480p SD (e.g. 854x480, 720x480).
    Res480p,
    /// 720p HD (1280x720).
    Res720p,
    /// 1080p Full HD (1920x1080).
    Res1080p,
    /// 1440p QHD / 2K (2560x1440).
    Res1440p,
    /// 2160p 4K UHD (3840x2160+).
    #[allow(non_camel_case_types)]
    Res2160p_4K,
    /// 4320p 8K UHD (7680x4320+).
    #[allow(non_camel_case_types)]
    Res4320p_8K,
    /// Non-standard resolution with width and height.
    ResOther(u32, u32),
}

impl ResolutionLabel {
    /// Categorizes pixel dimensions into a standard resolution label.
    pub fn from_dimensions(width: u32, height: u32) -> Self {
        let max_dim = width.max(height);
        let min_dim = width.min(height);

        if max_dim >= 7000 || min_dim >= 4000 {
            Self::Res4320p_8K
        } else if max_dim >= 3800 || min_dim >= 2000 {
            Self::Res2160p_4K
        } else if max_dim >= 2500 || min_dim >= 1400 {
            Self::Res1440p
        } else if max_dim >= 1800 || min_dim >= 1000 {
            Self::Res1080p
        } else if max_dim >= 1200 || min_dim >= 700 {
            Self::Res720p
        } else if max_dim >= 600 || min_dim >= 400 {
            Self::Res480p
        } else {
            Self::ResOther(width, height)
        }
    }

    /// Display string for user interface and streaming selectors.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Res4320p_8K => "8K",
            Self::Res2160p_4K => "4K",
            Self::Res1440p => "1440p",
            Self::Res1080p => "1080p",
            Self::Res720p => "720p",
            Self::Res480p => "480p",
            Self::ResOther(_, _) => "SD",
        }
    }

    /// Numeric rank for comparison and sorting (higher = better quality).
    pub fn quality_rank(&self) -> u32 {
        match self {
            Self::ResOther(w, h) => (*w).min(*h),
            Self::Res480p => 480,
            Self::Res720p => 720,
            Self::Res1080p => 1080,
            Self::Res1440p => 1440,
            Self::Res2160p_4K => 2160,
            Self::Res4320p_8K => 4320,
        }
    }
}

impl PartialOrd for ResolutionLabel {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ResolutionLabel {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.quality_rank().cmp(&other.quality_rank())
    }
}

impl fmt::Display for ResolutionLabel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// High Dynamic Range (HDR) color formatting profiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HdrFormat {
    /// Standard Dynamic Range (BT.709, 8-bit).
    Sdr,
    /// HDR10 (BT.2020, 10-bit, static metadata).
    Hdr10,
    /// HDR10+ (BT.2020, 10-bit, dynamic metadata).
    Hdr10Plus,
    /// Dolby Vision (Proprietary dynamic metadata).
    DolbyVision,
    /// Hybrid Log-Gamma (Broadcast standard).
    Hlg,
}

impl HdrFormat {
    /// Parses HDR format from codec/stream metadata tags.
    pub fn from_str_loose(s: &str) -> Self {
        let clean = s.trim().to_lowercase().replace(['-', '_', ' '], "");
        if clean.contains("dolbyvision") || clean.contains("dovi") || clean.contains("dv") {
            Self::DolbyVision
        } else if clean.contains("hdr10plus") || clean.contains("hdr10+") {
            Self::Hdr10Plus
        } else if clean.contains("hdr10") || clean.contains("smpte2084") || clean.contains("bt2020")
        {
            Self::Hdr10
        } else if clean.contains("hlg") || clean.contains("arib") {
            Self::Hlg
        } else {
            Self::Sdr
        }
    }

    /// Whether this format represents any form of HDR.
    pub fn is_hdr(&self) -> bool {
        !matches!(self, Self::Sdr)
    }

    /// UI display label.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Sdr => "SDR",
            Self::Hdr10 => "HDR10",
            Self::Hdr10Plus => "HDR10+",
            Self::DolbyVision => "Dolby Vision",
            Self::Hlg => "HLG",
        }
    }
}

impl fmt::Display for HdrFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Standardized audio codecs.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AudioCodec {
    /// Advanced Audio Coding (AAC).
    Aac,
    /// Dolby Digital (AC-3).
    Ac3,
    /// Dolby Digital Plus (E-AC-3).
    Eac3,
    /// DTS Digital Surround.
    Dts,
    /// DTS-HD Master Audio.
    DtsHd,
    /// Dolby TrueHD.
    TrueHd,
    /// Free Lossless Audio Codec (FLAC).
    Flac,
    /// Opus Audio.
    Opus,
    /// MPEG-1 Audio Layer III (MP3).
    Mp3,
    /// Ogg Vorbis.
    Vorbis,
    /// Pulse Code Modulation (Lossless uncompressed).
    Pcm,
    /// Unclassified or custom audio codec.
    Other(String),
}

impl AudioCodec {
    /// Parses codec string from probe output.
    pub fn from_str_loose(s: &str) -> Self {
        let clean = s.trim().to_lowercase().replace(['-', '_'], "");
        match clean.as_str() {
            "aac" | "mp4a" => Self::Aac,
            "ac3" => Self::Ac3,
            "eac3" | "ec3" => Self::Eac3,
            "dts" => Self::Dts,
            "dtshd" | "dtsma" => Self::DtsHd,
            "truehd" => Self::TrueHd,
            "flac" => Self::Flac,
            "opus" => Self::Opus,
            "mp3" => Self::Mp3,
            "vorbis" => Self::Vorbis,
            "pcm" | "pcm_s16le" | "pcm_s24le" | "pcm_s32le" => Self::Pcm,
            other => Self::Other(other.to_string()),
        }
    }

    /// Whether the codec is natively supported by standard modern web browsers.
    pub fn is_browser_native(&self) -> bool {
        matches!(self, Self::Aac | Self::Mp3 | Self::Opus | Self::Flac)
    }

    /// UI display string.
    pub fn as_str(&self) -> &str {
        match self {
            Self::Aac => "AAC",
            Self::Ac3 => "AC-3",
            Self::Eac3 => "E-AC-3",
            Self::Dts => "DTS",
            Self::DtsHd => "DTS-HD MA",
            Self::TrueHd => "TrueHD",
            Self::Flac => "FLAC",
            Self::Opus => "Opus",
            Self::Mp3 => "MP3",
            Self::Vorbis => "Vorbis",
            Self::Pcm => "PCM",
            Self::Other(s) => s.as_str(),
        }
    }
}

impl fmt::Display for AudioCodec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Standardized audio channel layouts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum AudioChannels {
    /// Mono (1.0).
    Mono,
    /// Stereo (2.0).
    Stereo,
    /// 5.1 Surround (FL, FR, FC, LFE, SL, SR).
    Surround51,
    /// 7.1 Surround (FL, FR, FC, LFE, SL, SR, BL, BR).
    Surround71,
    /// Spatial 3D Audio / Dolby Atmos.
    Atmos,
    /// Custom channel count.
    Custom(u8),
}

impl AudioChannels {
    /// Maps channel count integer to standard layout.
    pub fn from_count(count: u8) -> Self {
        match count {
            1 => Self::Mono,
            2 => Self::Stereo,
            6 => Self::Surround51,
            8 => Self::Surround71,
            other => Self::Custom(other),
        }
    }

    /// Numeric channel count.
    pub fn count(&self) -> u8 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
            Self::Atmos => 8,
            Self::Custom(c) => *c,
        }
    }

    /// UI display label.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Mono => "1.0 Mono",
            Self::Stereo => "2.0 Stereo",
            Self::Surround51 => "5.1 Surround",
            Self::Surround71 => "7.1 Surround",
            Self::Atmos => "Dolby Atmos",
            Self::Custom(_) => "Custom",
        }
    }
}

impl fmt::Display for AudioChannels {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Standardized subtitle format types.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SubtitleCodec {
    /// SubRip text subtitle (.srt).
    SubRip,
    /// Advanced SubStation Alpha (.ass / .ssa).
    Ass,
    /// Web Video Text Tracks (.vtt).
    WebVtt,
    /// Blu-ray PGS bitmap subtitle.
    Pgs,
    /// DVD VobSub bitmap subtitle.
    VobSub,
    /// DVB bitmap subtitle.
    DvbSub,
    /// Unclassified subtitle format.
    Other(String),
}

impl SubtitleCodec {
    /// Parses subtitle codec name.
    pub fn from_str_loose(s: &str) -> Self {
        let clean = s.trim().to_lowercase().replace(['-', '_'], "");
        match clean.as_str() {
            "subrip" | "srt" => Self::SubRip,
            "ass" | "ssa" => Self::Ass,
            "webvtt" | "vtt" => Self::WebVtt,
            "pgs" | "hdmvpgssubtitle" => Self::Pgs,
            "vobsub" | "dvdsub" => Self::VobSub,
            "dvbsub" => Self::DvbSub,
            other => Self::Other(other.to_string()),
        }
    }

    /// Whether subtitle is text-based (can be converted to WebVTT without OCR).
    pub fn is_text_based(&self) -> bool {
        matches!(self, Self::SubRip | Self::Ass | Self::WebVtt)
    }

    /// Whether subtitle is bitmap/image-based (requires burn-in or client rasterization).
    pub fn is_bitmap(&self) -> bool {
        matches!(self, Self::Pgs | Self::VobSub | Self::DvbSub)
    }

    /// UI display label.
    pub fn as_str(&self) -> &str {
        match self {
            Self::SubRip => "SRT",
            Self::Ass => "ASS",
            Self::WebVtt => "WebVTT",
            Self::Pgs => "PGS",
            Self::VobSub => "VobSub",
            Self::DvbSub => "DVB-Sub",
            Self::Other(s) => s.as_str(),
        }
    }
}

impl fmt::Display for SubtitleCodec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Episodic series production status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SeriesStatus {
    /// Currently airing or renewed.
    Continuing,
    /// Concluded or canceled.
    Ended,
    /// In production / upcoming.
    Upcoming,
}

impl SeriesStatus {
    /// Parses series status loosely.
    pub fn from_str_loose(s: &str) -> Option<Self> {
        let clean = s.trim().to_lowercase();
        match clean.as_str() {
            "continuing" | "returning series" | "in production" | "ongoing" => {
                Some(Self::Continuing)
            }
            "ended" | "concluded" | "canceled" | "cancelled" => Some(Self::Ended),
            "upcoming" | "planned" | "pilot" => Some(Self::Upcoming),
            _ => None,
        }
    }

    /// UI display label.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Continuing => "Continuing",
            Self::Ended => "Ended",
            Self::Upcoming => "Upcoming",
        }
    }
}

/// Supported electronic book / publication formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BookFormat {
    /// Electronic Publication (.epub).
    Epub,
    /// Portable Document Format (.pdf).
    Pdf,
    /// Comic Book ZIP (.cbz).
    Cbz,
    /// Comic Book RAR (.cbr).
    Cbr,
    /// Mobipocket (.mobi).
    Mobi,
}

impl BookFormat {
    /// Classifies format from file extension.
    pub fn from_extension(ext: &str) -> Option<Self> {
        match ext.trim_start_matches('.').to_lowercase().as_str() {
            "epub" => Some(Self::Epub),
            "pdf" => Some(Self::Pdf),
            "cbz" => Some(Self::Cbz),
            "cbr" => Some(Self::Cbr),
            "mobi" => Some(Self::Mobi),
            _ => None,
        }
    }
}
