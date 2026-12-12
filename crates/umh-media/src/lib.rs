//! `umh-media`: Media domains, classification, metadata management, and catalog engine for Universal Media Hub.
//!
//! Governed by: FR-MED-001, FR-MED-002, FR-MED-005, FR-MED-006, NFR-REL-004, ADR-006, ADR-007, UMH-ARCH-BASELINE-V1.0

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod catalog;
pub mod error;
pub mod exif;
pub mod metadata;
pub mod models;
pub mod nfo;
pub mod probe;
pub mod r2_cache;
pub mod scanner;
pub mod sidecar;
pub mod stream_info;
pub mod taxonomy;
pub mod trickplay;
pub mod watch_history;

pub use catalog::{
    detect_edition, generate_sort_title, group_movie_versions, parse_episode_numbers,
    sanitize_title, MediaCatalog,
};
pub use error::{MediaError, Result};
pub use exif::{parse_exif_bytes, parse_exif_from_file, PhotoExifMetadata};
pub use metadata::{
    resolve_episode_metadata, resolve_movie_metadata, resolve_series_metadata,
    resolve_track_metadata,
};
pub use models::{
    AudioStreamSummary, Book, CastMember, Episode, MediaDomain, MediaVersion, Movie, PersonalVideo,
    Photo, Season, Series, SubtitleStreamSummary, Track,
};
pub use nfo::{parse_nfo, NfoDocument, NfoEpisode, NfoMovie, NfoSeries};
pub use probe::{
    MediaProbeConfig, MediaProber, MockProbeRunner, ProbeCommandRunner, ProcessProbeRunner,
    DEFAULT_MAX_PROBE_OUTPUT_BYTES, DEFAULT_PROBE_TIMEOUT_SECS,
};
pub use r2_cache::{
    R2AssetKind, R2AssetMirror, R2CacheConfig, R2MirrorStatus, DEFAULT_R2_MAX_ASSET_BYTES,
    DEFAULT_R2_MAX_TOTAL_BYTES, DEFAULT_R2_PRESIGN_TTL_SECS,
};
pub use scanner::{
    DiscoveredCandidate, FileFingerprint, MediaScanner, QuarantineEntry, ScannerConfig,
    ScannerPhase, ScannerProgress, DEFAULT_DISCOVERY_QUEUE_BOUND, DEFAULT_MAX_CONCURRENT_PROBES,
    DEFAULT_PROBE_QUEUE_BOUND,
};
pub use sidecar::{
    normalize_language_code, parse_subtitle_filename, scan_directory_sidecars,
    scan_sidecars_from_entries, DiscoveredSidecars, SidecarAsset, SidecarKind, SidecarSubtitle,
};
pub use stream_info::{
    parse_probe_json, AudioStreamInfo, ChapterInfo, ContainerFormat, MediaProbeResult,
    SubtitleStreamInfo, VideoStreamInfo,
};
pub use taxonomy::{
    AudioChannels, AudioCodec, BookFormat, ContentRating, Genre, HdrFormat, ResolutionLabel,
    SeriesStatus, SubtitleCodec,
};
pub use trickplay::{
    build_trickplay_sprite_args, format_webvtt_timestamp, render_trickplay_sprite_vtt,
    MockTrickplayRunner, ProcessTrickplayRunner, TrickplayCommandRunner, TrickplayConfig,
    TrickplayGenerator, TrickplayJobRequest, TrickplaySpriteResult, DEFAULT_TRICKPLAY_COLUMNS,
    DEFAULT_TRICKPLAY_INTERVAL_SECS, DEFAULT_TRICKPLAY_MAX_CONCURRENT, DEFAULT_TRICKPLAY_ROWS,
    DEFAULT_TRICKPLAY_TILE_HEIGHT, DEFAULT_TRICKPLAY_TILE_WIDTH, DEFAULT_TRICKPLAY_TIMEOUT_SECS,
};
pub use watch_history::{
    NextUpEpisode, PlaybackState, WatchHistoryManager, WatchProgress, COMPLETION_THRESHOLD_RATIO,
    MIN_PROGRESS_RATIO, MIN_PROGRESS_SECS,
};
