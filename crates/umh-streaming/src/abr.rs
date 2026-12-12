//! Adaptive Bitrate (ABR) ladder and HLS playlist generator (`FR-STM-002`, `FR-STM-003`, `ADR-006`).
//!
//! Enforces:
//! - **Source-Capped Ladder Rule (`FR-STM-002`):** Transcoding never upscales beyond source resolution
//!   or source bitrate.
//! - **4-Second Keyframe Alignment (`FR-STM-003`):** HLS segments are aligned to 4.0s boundaries.
//! - **RFC 8216 HLS Compliance:** Standard master and media variant playlist outputs.

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use std::fmt::Write as _;
use umh_media::taxonomy::ResolutionLabel;

/// Standard segment duration in seconds for HLS streaming (`FR-STM-003`).
pub const DEFAULT_HLS_SEGMENT_DURATION_SECS: f64 = 4.0;

/// Target HLS segment integer duration ceiling (#EXT-X-TARGETDURATION).
pub const DEFAULT_HLS_TARGET_DURATION_SECS: u32 = 4;

/// Default CMAF fMP4 initialization segment filename (`#EXT-X-MAP`).
pub const DEFAULT_CMAF_INIT_FILENAME: &str = "init.mp4";

/// Maps normalized video codecs onto RFC 6381 CMAF codec identifiers for `#EXT-X-STREAM-INF`.
pub fn cmaf_rfc6381_video_codec(normalized_codec: &str) -> &'static str {
    match normalized_codec.trim().to_ascii_lowercase().as_str() {
        "hevc" | "h265" | "hvc1" | "hev1" => "hvc1.1.6.L120.B0",
        "av1" | "av01" => "av01.0.08M.08",
        "vp9" | "vp09" => "vp09.00.41.08",
        _ => "avc1.640028",
    }
}

/// Single encoding tier within the Adaptive Bitrate ladder.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AbrTier {
    /// Human-readable tier label (e.g. "1080p", "720p", "480p", "360p").
    pub name: String,
    /// Video resolution tier categorization.
    pub resolution: ResolutionLabel,
    /// Coded frame width in pixels.
    pub width: u32,
    /// Coded frame height in pixels.
    pub height: u32,
    /// Target video bitrate in kbps.
    pub video_bitrate_kbps: u32,
    /// Target audio bitrate in kbps.
    pub audio_bitrate_kbps: u32,
    /// Segment duration in seconds.
    pub segment_duration_secs: f64,
    /// RFC 6381 codec identifier string.
    pub codecs: String,
}

impl AbrTier {
    /// Calculates total stream bitrate in bits per second (video + audio).
    pub fn total_bandwidth_bps(&self) -> u64 {
        u64::from(self.video_bitrate_kbps + self.audio_bitrate_kbps) * 1000
    }

    /// Formats resolution as width x height string (e.g. "1920x1080").
    pub fn resolution_str(&self) -> String {
        format!("{}x{}", self.width, self.height)
    }
}

/// Source-capped Adaptive Bitrate ladder specification (`FR-STM-002`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AbrLadder {
    /// Resolution of the source media item.
    pub source_resolution: ResolutionLabel,
    /// Overall bitrate of the source media item in kbps.
    pub source_bitrate_kbps: u32,
    /// Ordered encoding tiers (descending from highest quality to lowest).
    pub tiers: Vec<AbrTier>,
}

impl AbrLadder {
    /// Generates a source-capped ABR transcode ladder based on source media characteristics
    /// and optional client WAN bandwidth limitations.
    pub fn generate(
        source_resolution: ResolutionLabel,
        source_bitrate_kbps: u32,
        max_bandwidth_kbps: Option<u32>,
    ) -> Self {
        // Base candidate tiers per Section 6 of Streaming Architecture (1080p, 720p, 480p, 360p)
        let candidates = [
            AbrTier {
                name: "1080p".into(),
                resolution: ResolutionLabel::Res1080p,
                width: 1920,
                height: 1080,
                video_bitrate_kbps: 8000,
                audio_bitrate_kbps: 192,
                segment_duration_secs: DEFAULT_HLS_SEGMENT_DURATION_SECS,
                codecs: "avc1.640028,mp4a.40.2".into(),
            },
            AbrTier {
                name: "720p".into(),
                resolution: ResolutionLabel::Res720p,
                width: 1280,
                height: 720,
                video_bitrate_kbps: 3500,
                audio_bitrate_kbps: 160,
                segment_duration_secs: DEFAULT_HLS_SEGMENT_DURATION_SECS,
                codecs: "avc1.4d401f,mp4a.40.2".into(),
            },
            AbrTier {
                name: "480p".into(),
                resolution: ResolutionLabel::Res480p,
                width: 854,
                height: 480,
                video_bitrate_kbps: 1500,
                audio_bitrate_kbps: 128,
                segment_duration_secs: DEFAULT_HLS_SEGMENT_DURATION_SECS,
                codecs: "avc1.4d401e,mp4a.40.2".into(),
            },
            AbrTier {
                name: "360p".into(),
                resolution: ResolutionLabel::ResOther(640, 360),
                width: 640,
                height: 360,
                video_bitrate_kbps: 800,
                audio_bitrate_kbps: 96,
                segment_duration_secs: DEFAULT_HLS_SEGMENT_DURATION_SECS,
                codecs: "avc1.4d4015,mp4a.40.2".into(),
            },
        ];

        // 1. Source-Capped Rule (FR-STM-002): Never upscale beyond source resolution
        let source_rank = source_resolution.quality_rank();
        let mut eligible_tiers: Vec<AbrTier> = candidates
            .into_iter()
            .filter(|tier| tier.resolution.quality_rank() <= source_rank)
            .collect();

        // If source resolution is below 360p, ensure at least one custom baseline tier
        if eligible_tiers.is_empty() {
            eligible_tiers.push(AbrTier {
                name: "SD".into(),
                resolution: source_resolution,
                width: 480,
                height: 270,
                video_bitrate_kbps: source_bitrate_kbps.clamp(250, 500),
                audio_bitrate_kbps: 64,
                segment_duration_secs: DEFAULT_HLS_SEGMENT_DURATION_SECS,
                codecs: "avc1.4d4015,mp4a.40.2".into(),
            });
        }

        // 2. Source-Capped Rule (FR-STM-002): Never exceed source bitrate on matching resolution
        for tier in &mut eligible_tiers {
            if tier.resolution.quality_rank() == source_rank
                && source_bitrate_kbps < tier.video_bitrate_kbps
            {
                let effective_v_bitrate = source_bitrate_kbps
                    .saturating_sub(tier.audio_bitrate_kbps)
                    .max(300);
                tier.video_bitrate_kbps = effective_v_bitrate;
            }
        }

        // 3. Bandwidth limitation filtering
        if let Some(cap) = max_bandwidth_kbps {
            let mut bandwidth_filtered: Vec<AbrTier> = eligible_tiers
                .iter()
                .filter(|t| (t.video_bitrate_kbps + t.audio_bitrate_kbps) <= cap)
                .cloned()
                .collect();

            if bandwidth_filtered.is_empty() {
                // If even the lowest tier exceeds bandwidth, preserve lowest tier with clamped bitrate
                if let Some(mut lowest) = eligible_tiers.last().cloned() {
                    let audio_rate = lowest.audio_bitrate_kbps.min(cap / 3).max(32);
                    lowest.audio_bitrate_kbps = audio_rate;
                    lowest.video_bitrate_kbps = cap.saturating_sub(audio_rate).max(150);
                    bandwidth_filtered.push(lowest);
                }
            }
            eligible_tiers = bandwidth_filtered;
        }

        Self {
            source_resolution,
            source_bitrate_kbps,
            tiers: eligible_tiers,
        }
    }

    /// Highest quality tier available in the ladder.
    pub fn top_tier(&self) -> Option<&AbrTier> {
        self.tiers.first()
    }

    /// Lowest quality tier available in the ladder.
    pub fn bottom_tier(&self) -> Option<&AbrTier> {
        self.tiers.last()
    }

    /// Number of active tiers.
    pub fn tier_count(&self) -> usize {
        self.tiers.len()
    }
}

/// Metadata describing a single generated HLS media segment (`FR-STM-003`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HlsSegment {
    /// Zero-indexed sequential segment number.
    pub sequence: u64,
    /// Relative filename (e.g. "segment_000.m4s" or "segment_000.ts").
    pub filename: String,
    /// Duration of this segment in seconds.
    pub duration_secs: f64,
    /// Exact byte size of the segment file.
    pub size_bytes: u64,
    /// Unix timestamp when segment was generated.
    pub timestamp_secs: u64,
}

/// Generates an RFC 8216 compliant HLS Master Playlist (`master.m3u8`).
pub fn generate_master_playlist(ladder: &AbrLadder, variant_dir_prefix: &str) -> String {
    let mut out = String::with_capacity(1024);
    out.push_str("#EXTM3U\n");
    out.push_str("#EXT-X-VERSION:6\n");
    out.push_str("#EXT-X-INDEPENDENT-SEGMENTS\n\n");

    for (idx, tier) in ladder.tiers.iter().enumerate() {
        let bandwidth = tier.total_bandwidth_bps();
        let avg_bandwidth = (bandwidth as f64 * 0.95) as u64;
        let res = tier.resolution_str();
        let codecs = &tier.codecs;

        let _ = writeln!(
            out,
            "#EXT-X-STREAM-INF:BANDWIDTH={bandwidth},AVERAGE-BANDWIDTH={avg_bandwidth},RESOLUTION={res},CODECS=\"{codecs}\""
        );
        let prefix = variant_dir_prefix.trim_end_matches('/');
        if prefix.is_empty() {
            let _ = writeln!(out, "stream_{idx}/index.m3u8\n");
        } else {
            let _ = writeln!(out, "{prefix}/stream_{idx}/index.m3u8\n");
        }
    }

    out
}

/// Generates an RFC 8216 compliant CMAF (`fMP4`) HLS Media Variant Playlist (`index.m3u8`).
pub fn generate_media_playlist(
    segments: &[HlsSegment],
    target_duration_secs: u32,
    is_complete: bool,
    media_sequence: u64,
) -> String {
    generate_cmaf_media_playlist(
        segments,
        target_duration_secs,
        is_complete,
        media_sequence,
        Some(DEFAULT_CMAF_INIT_FILENAME),
    )
}

/// Generates an RFC 8216 v7 CMAF/fMP4 Media Variant Playlist with optional `#EXT-X-MAP` init header.
pub fn generate_cmaf_media_playlist(
    segments: &[HlsSegment],
    target_duration_secs: u32,
    is_complete: bool,
    media_sequence: u64,
    init_segment_uri: Option<&str>,
) -> String {
    let mut out = String::with_capacity(2048);
    out.push_str("#EXTM3U\n");
    out.push_str("#EXT-X-VERSION:7\n");
    out.push_str("#EXT-X-INDEPENDENT-SEGMENTS\n");
    let _ = writeln!(out, "#EXT-X-TARGETDURATION:{target_duration_secs}");
    let _ = writeln!(out, "#EXT-X-MEDIA-SEQUENCE:{media_sequence}");
    out.push_str("#EXT-X-PLAYLIST-TYPE:EVENT\n");
    if let Some(init_uri) = init_segment_uri.map(str::trim).filter(|s| !s.is_empty()) {
        let _ = writeln!(out, "#EXT-X-MAP:URI=\"{init_uri}\"");
    }
    out.push('\n');

    for seg in segments {
        let _ = writeln!(out, "#EXTINF:{:.6},", seg.duration_secs);
        let _ = writeln!(out, "{}", seg.filename);
    }

    if is_complete {
        out.push_str("#EXT-X-ENDLIST\n");
    }

    out
}
