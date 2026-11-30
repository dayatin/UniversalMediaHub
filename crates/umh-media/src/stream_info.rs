//! Technical stream metadata models and FFprobe JSON parser (`FR-MED-001`, `ADR-007`).
//!
//! Provides strongly typed representations of container formats, video streams,
//! audio channels, subtitle tracks, and chapter markers.

#![forbid(unsafe_code)]

use crate::error::{MediaError, Result};
use crate::models::{AudioStreamSummary, MediaVersion, SubtitleStreamSummary};
use crate::taxonomy::{AudioChannels, AudioCodec, HdrFormat, ResolutionLabel, SubtitleCodec};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Container-level format metadata.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ContainerFormat {
    /// Format identifier name (e.g. "matroska,webm", "mov,mp4,m4a,3gp").
    pub format_name: String,
    /// Human-readable container title.
    pub format_long_name: Option<String>,
    /// Container runtime duration in seconds.
    pub duration_secs: f64,
    /// Total file size in bytes.
    pub size_bytes: u64,
    /// Overall stream bitrate in kbps.
    pub bitrate_kbps: Option<u32>,
    /// Global metadata tags (e.g. encoder, creation_time, title).
    pub tags: HashMap<String, String>,
}

/// Detailed video stream technical metadata.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VideoStreamInfo {
    /// 0-indexed stream position in container.
    pub index: u32,
    /// Codec identifier (e.g. "hevc", "h264", "av1", "vp9").
    pub codec_name: String,
    /// Codec profile (e.g. "Main 10", "High", "Main").
    pub profile: Option<String>,
    /// Coded frame width in pixels.
    pub width: u32,
    /// Coded frame height in pixels.
    pub height: u32,
    /// Display aspect ratio string (e.g. "16:9", "2.39:1").
    pub display_aspect_ratio: Option<String>,
    /// Effective frame rate in frames per second (e.g. 23.976, 24.0, 60.0).
    pub frame_rate: f32,
    /// Pixel format string (e.g. "yuv420p10le", "yuv420p").
    pub pixel_format: Option<String>,
    /// Color space matrix (e.g. "bt2020nc", "bt709").
    pub color_space: Option<String>,
    /// Color transfer characteristics (e.g. "smpte2084", "bt709", "arib-std-b67").
    pub color_transfer: Option<String>,
    /// Color primaries (e.g. "bt2020", "bt709").
    pub color_primaries: Option<String>,
    /// Evaluated High Dynamic Range format profile.
    pub hdr: HdrFormat,
    /// Color bit depth per channel (e.g. 8, 10, 12).
    pub bit_depth: u8,
    /// Video track bitrate in kbps if available.
    pub bitrate_kbps: Option<u32>,
    /// Video duration in seconds if different from container.
    pub duration_secs: Option<f64>,
    /// Stream metadata tags.
    pub tags: HashMap<String, String>,
}

/// Detailed audio stream technical metadata.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioStreamInfo {
    /// 0-indexed stream position in container.
    pub index: u32,
    /// High-level audio codec taxonomy.
    pub codec: AudioCodec,
    /// Raw codec string from probe.
    pub codec_name: String,
    /// Codec profile (e.g. "LC", "HE-AAC").
    pub profile: Option<String>,
    /// Audio channel layout category.
    pub channels: AudioChannels,
    /// Discrete channel count (1, 2, 6, 8).
    pub channel_count: u8,
    /// Channel layout descriptor (e.g. "5.1(side)", "stereo").
    pub channel_layout: Option<String>,
    /// Audio sampling rate in Hertz (e.g. 48000, 44100).
    pub sample_rate_hz: u32,
    /// Audio bitrate in kbps.
    pub bitrate_kbps: Option<u32>,
    /// ISO 639-2 language code (e.g. "eng", "fra", "jpn").
    pub language: Option<String>,
    /// Track title or description.
    pub title: Option<String>,
    /// Whether marked as default stream.
    pub is_default: bool,
}

/// Detailed subtitle stream technical metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubtitleStreamInfo {
    /// 0-indexed stream position in container.
    pub index: u32,
    /// Subtitle codec taxonomy.
    pub codec: SubtitleCodec,
    /// Raw codec string from probe.
    pub codec_name: String,
    /// ISO 639-2 language code.
    pub language: Option<String>,
    /// Subtitle title or description.
    pub title: Option<String>,
    /// Whether marked as default stream.
    pub is_default: bool,
    /// Whether marked as forced subtitle.
    pub is_forced: bool,
    /// Whether marked as hearing impaired (SDH).
    pub is_sdh: bool,
}

/// Chapter navigation marker within a media container.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChapterInfo {
    /// Unique chapter index or ID.
    pub id: i64,
    /// Chapter start time in seconds.
    pub start_secs: f64,
    /// Chapter end time in seconds.
    pub end_secs: f64,
    /// Chapter title if available.
    pub title: Option<String>,
}

/// Comprehensive probe result analyzing a media container and all child streams (`FR-MED-001`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaProbeResult {
    /// Container-level format summary.
    pub container: ContainerFormat,
    /// Probed video streams.
    pub video_streams: Vec<VideoStreamInfo>,
    /// Probed audio streams.
    pub audio_streams: Vec<AudioStreamInfo>,
    /// Probed subtitle streams.
    pub subtitle_streams: Vec<SubtitleStreamInfo>,
    /// Probed chapter markers.
    pub chapters: Vec<ChapterInfo>,
}

impl MediaProbeResult {
    /// Primary video stream (first video stream in container).
    pub fn primary_video_stream(&self) -> Option<&VideoStreamInfo> {
        self.video_streams.first()
    }

    /// Default audio stream, or first audio stream if none flagged default.
    pub fn default_audio_stream(&self) -> Option<&AudioStreamInfo> {
        self.audio_streams
            .iter()
            .find(|a| a.is_default)
            .or_else(|| self.audio_streams.first())
    }

    /// Default subtitle stream, prioritizing default or forced streams.
    pub fn default_subtitle_stream(&self) -> Option<&SubtitleStreamInfo> {
        self.subtitle_streams
            .iter()
            .find(|s| s.is_default || s.is_forced)
    }

    /// Constructs a `MediaVersion` representation suitable for catalog persistence (`FR-MED-005`).
    pub fn to_media_version(
        &self,
        version_id: &str,
        file_id: &str,
        host_id: &str,
        edition: Option<&str>,
    ) -> Option<MediaVersion> {
        let video = self.primary_video_stream()?;

        let audio_summaries: Vec<AudioStreamSummary> = self
            .audio_streams
            .iter()
            .map(|a| AudioStreamSummary {
                stream_index: a.index,
                codec: a.codec.clone(),
                channels: a.channels,
                language: a.language.clone(),
                title: a.title.clone(),
                bitrate_kbps: a.bitrate_kbps,
                sample_rate_hz: Some(a.sample_rate_hz),
                is_default: a.is_default,
            })
            .collect();

        let subtitle_summaries: Vec<SubtitleStreamSummary> = self
            .subtitle_streams
            .iter()
            .map(|s| SubtitleStreamSummary {
                stream_index: s.index,
                codec: s.codec.clone(),
                language: s.language.clone(),
                title: s.title.clone(),
                is_default: s.is_default,
                is_forced: s.is_forced,
                is_sdh: s.is_sdh,
                is_external: false,
                external_path: None,
            })
            .collect();

        let resolution = ResolutionLabel::from_dimensions(video.width, video.height);
        let bitrate_kbps = self
            .container
            .bitrate_kbps
            .or(video.bitrate_kbps)
            .unwrap_or(4000);

        Some(MediaVersion {
            version_id: version_id.to_string(),
            file_id: file_id.to_string(),
            host_id: host_id.to_string(),
            resolution,
            width: video.width,
            height: video.height,
            video_codec: video.codec_name.clone(),
            bitrate_kbps,
            hdr: video.hdr,
            frame_rate: video.frame_rate,
            audio_streams: audio_summaries,
            subtitle_streams: subtitle_summaries,
            edition: edition.map(|s| s.to_string()),
        })
    }
}

// ============================================================================
// FFprobe Raw JSON Parsing Structures
// ============================================================================

#[derive(Debug, Deserialize)]
struct RawFfprobeOutput {
    format: Option<RawFormat>,
    #[serde(default)]
    streams: Vec<RawStream>,
    #[serde(default)]
    chapters: Vec<RawChapter>,
}

#[derive(Debug, Deserialize)]
struct RawFormat {
    format_name: Option<String>,
    format_long_name: Option<String>,
    duration: Option<String>,
    size: Option<String>,
    bit_rate: Option<String>,
    #[serde(default)]
    tags: HashMap<String, String>,
}

#[derive(Debug, Deserialize)]
struct RawStream {
    index: u32,
    codec_name: Option<String>,
    profile: Option<String>,
    codec_type: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    display_aspect_ratio: Option<String>,
    r_frame_rate: Option<String>,
    avg_frame_rate: Option<String>,
    pix_fmt: Option<String>,
    color_space: Option<String>,
    color_transfer: Option<String>,
    color_primaries: Option<String>,
    bits_per_raw_sample: Option<String>,
    channels: Option<u8>,
    channel_layout: Option<String>,
    sample_rate: Option<String>,
    bit_rate: Option<String>,
    duration: Option<String>,
    #[serde(default)]
    disposition: HashMap<String, u8>,
    #[serde(default)]
    tags: HashMap<String, String>,
}

#[derive(Debug, Deserialize)]
struct RawChapter {
    id: Option<i64>,
    start_time: Option<String>,
    end_time: Option<String>,
    #[serde(default)]
    tags: HashMap<String, String>,
}

/// Parses frame rate fraction (e.g. "24/1", "30000/1001", "23.976").
fn parse_frame_rate(s: &str) -> Option<f32> {
    if let Some((num_str, den_str)) = s.split_once('/') {
        let num: f32 = num_str.trim().parse().ok()?;
        let den: f32 = den_str.trim().parse().ok()?;
        if den > 0.0 {
            Some(num / den)
        } else {
            None
        }
    } else {
        s.trim().parse().ok()
    }
}

/// Detects HDR format profile from video stream color characteristics.
fn evaluate_hdr_format(stream: &RawStream) -> HdrFormat {
    let transfer = stream
        .color_transfer
        .as_deref()
        .unwrap_or("")
        .to_lowercase();
    let primaries = stream
        .color_primaries
        .as_deref()
        .unwrap_or("")
        .to_lowercase();

    // Check tags or side data for Dolby Vision / HDR10+
    for (k, v) in &stream.tags {
        let k_lower = k.to_lowercase();
        let v_lower = v.to_lowercase();
        if k_lower.contains("dovi") || v_lower.contains("dolby vision") {
            return HdrFormat::DolbyVision;
        }
        if v_lower.contains("hdr10+") {
            return HdrFormat::Hdr10Plus;
        }
    }

    if transfer == "smpte2084" || transfer == "smpte 2084" {
        HdrFormat::Hdr10
    } else if transfer == "arib-std-b67" || transfer == "hlg" {
        HdrFormat::Hlg
    } else if primaries == "bt2020" {
        HdrFormat::Hdr10
    } else {
        HdrFormat::Sdr
    }
}

/// Pure parser function converting raw FFprobe JSON bytes into a structured `MediaProbeResult`.
///
/// Guaranteed never to panic on malformed, truncated, or malicious JSON inputs (`NFR-REL-004`).
pub fn parse_probe_json(json_bytes: &[u8]) -> Result<MediaProbeResult> {
    let raw: RawFfprobeOutput = serde_json::from_slice(json_bytes).map_err(|e| {
        MediaError::MalformedProbeOutput(format!("Failed to parse probe JSON: {e}"))
    })?;

    let raw_format = raw.format.ok_or_else(|| {
        MediaError::MalformedProbeOutput("FFprobe output missing format block".to_string())
    })?;

    let format_name = raw_format
        .format_name
        .unwrap_or_else(|| "unknown".to_string());
    let duration_secs: f64 = raw_format
        .duration
        .as_deref()
        .and_then(|d| d.parse().ok())
        .unwrap_or(0.0);
    let size_bytes: u64 = raw_format
        .size
        .as_deref()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let bitrate_kbps: Option<u32> = raw_format
        .bit_rate
        .as_deref()
        .and_then(|b| b.parse::<u64>().ok())
        .map(|b| (b / 1000) as u32);

    let container = ContainerFormat {
        format_name,
        format_long_name: raw_format.format_long_name,
        duration_secs,
        size_bytes,
        bitrate_kbps,
        tags: raw_format.tags,
    };

    let mut video_streams = Vec::new();
    let mut audio_streams = Vec::new();
    let mut subtitle_streams = Vec::new();

    for stream in raw.streams {
        let codec_type = stream.codec_type.as_deref().unwrap_or("").to_lowercase();
        let codec_name = stream
            .codec_name
            .clone()
            .unwrap_or_else(|| "unknown".to_string());

        let is_default = stream.disposition.get("default").copied().unwrap_or(0) == 1;
        let is_forced = stream.disposition.get("forced").copied().unwrap_or(0) == 1;
        let is_sdh = stream
            .disposition
            .get("hearing_impaired")
            .copied()
            .unwrap_or(0)
            == 1;

        let language = stream
            .tags
            .get("language")
            .or_else(|| stream.tags.get("LANGUAGE"))
            .cloned();
        let title = stream
            .tags
            .get("title")
            .or_else(|| stream.tags.get("TITLE"))
            .cloned();

        match codec_type.as_str() {
            "video" => {
                // Ignore attached picture / poster video streams
                if stream.disposition.get("attached_pic").copied().unwrap_or(0) == 1 {
                    continue;
                }

                let width = stream.width.unwrap_or(0);
                let height = stream.height.unwrap_or(0);

                let frame_rate = stream
                    .avg_frame_rate
                    .as_deref()
                    .and_then(parse_frame_rate)
                    .or_else(|| stream.r_frame_rate.as_deref().and_then(parse_frame_rate))
                    .unwrap_or(24.0);

                let hdr = evaluate_hdr_format(&stream);
                let bit_depth: u8 = stream
                    .bits_per_raw_sample
                    .as_deref()
                    .and_then(|b| b.parse().ok())
                    .unwrap_or(if hdr.is_hdr() { 10 } else { 8 });

                let stream_bitrate = stream
                    .bit_rate
                    .as_deref()
                    .and_then(|b| b.parse::<u64>().ok())
                    .map(|b| (b / 1000) as u32);
                let stream_duration = stream.duration.as_deref().and_then(|d| d.parse().ok());

                video_streams.push(VideoStreamInfo {
                    index: stream.index,
                    codec_name,
                    profile: stream.profile,
                    width,
                    height,
                    display_aspect_ratio: stream.display_aspect_ratio,
                    frame_rate,
                    pixel_format: stream.pix_fmt,
                    color_space: stream.color_space,
                    color_transfer: stream.color_transfer,
                    color_primaries: stream.color_primaries,
                    hdr,
                    bit_depth,
                    bitrate_kbps: stream_bitrate,
                    duration_secs: stream_duration,
                    tags: stream.tags,
                });
            }
            "audio" => {
                let codec = AudioCodec::from_str_loose(&codec_name);
                let channel_count = stream.channels.unwrap_or(2);
                let channels = AudioChannels::from_count(channel_count);
                let sample_rate_hz: u32 = stream
                    .sample_rate
                    .as_deref()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(48000);
                let stream_bitrate = stream
                    .bit_rate
                    .as_deref()
                    .and_then(|b| b.parse::<u64>().ok())
                    .map(|b| (b / 1000) as u32);

                audio_streams.push(AudioStreamInfo {
                    index: stream.index,
                    codec,
                    codec_name,
                    profile: stream.profile,
                    channels,
                    channel_count,
                    channel_layout: stream.channel_layout,
                    sample_rate_hz,
                    bitrate_kbps: stream_bitrate,
                    language,
                    title,
                    is_default,
                });
            }
            "subtitle" => {
                let codec = SubtitleCodec::from_str_loose(&codec_name);
                subtitle_streams.push(SubtitleStreamInfo {
                    index: stream.index,
                    codec,
                    codec_name,
                    language,
                    title,
                    is_default,
                    is_forced,
                    is_sdh,
                });
            }
            _ => {}
        }
    }

    let mut chapters = Vec::new();
    for (i, ch) in raw.chapters.into_iter().enumerate() {
        let id = ch.id.unwrap_or(i as i64);
        let start_secs: f64 = ch
            .start_time
            .as_deref()
            .and_then(|t| t.parse().ok())
            .unwrap_or(0.0);
        let end_secs: f64 = ch
            .end_time
            .as_deref()
            .and_then(|t| t.parse().ok())
            .unwrap_or(0.0);
        let title = ch.tags.get("title").cloned();

        chapters.push(ChapterInfo {
            id,
            start_secs,
            end_secs,
            title,
        });
    }

    Ok(MediaProbeResult {
        container,
        video_streams,
        audio_streams,
        subtitle_streams,
        chapters,
    })
}
