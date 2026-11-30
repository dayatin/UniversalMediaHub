//! HLS Stream Session coordinator and multi-bitrate segmenter arguments builder (`FR-STM-002`, `FR-STM-003`, `FR-STM-004`).
//!
//! Enforces:
//! - 4.0-second keyframe alignment (`-force_key_frames "expr:gte(t,n_forced*4)"` and `-hls_time 4`).
//! - Fragmented MP4 segmenting (`-hls_segment_type fmp4`).
//! - RFC 8216 playlist generation across source-capped ABR tiers.

#![forbid(unsafe_code)]

use crate::abr::{
    generate_master_playlist, generate_media_playlist, AbrLadder, AbrTier, HlsSegment,
    DEFAULT_HLS_TARGET_DURATION_SECS,
};
use crate::error::{Result, StreamingError};
use crate::supervisor::sanitize_arg;
use std::collections::HashMap;
use std::ffi::OsString;
use std::path::PathBuf;

/// Coordinates generated segments and playlists for an active ABR HLS streaming session.
#[derive(Debug, Clone, PartialEq)]
pub struct HlsStreamSession {
    /// Unique streaming session identifier.
    pub session_id: String,
    /// Associated source-capped ABR ladder.
    pub ladder: AbrLadder,
    /// Ephemeral scratch directory where playlists and segment files reside.
    pub scratch_dir: PathBuf,
    /// Segments generated per tier index.
    pub segments_by_tier: HashMap<usize, Vec<HlsSegment>>,
    /// Whether the entire transcode job has completed.
    pub is_complete: bool,
}

impl HlsStreamSession {
    /// Constructs a new HlsStreamSession.
    pub fn new(
        session_id: impl Into<String>,
        ladder: AbrLadder,
        scratch_dir: impl Into<PathBuf>,
    ) -> Self {
        Self {
            session_id: session_id.into(),
            ladder,
            scratch_dir: scratch_dir.into(),
            segments_by_tier: HashMap::new(),
            is_complete: false,
        }
    }

    /// Appends a newly completed segment to the specified tier index.
    pub fn add_segment(&mut self, tier_index: usize, segment: HlsSegment) -> Result<()> {
        if tier_index >= self.ladder.tier_count() {
            return Err(StreamingError::AbrTierNotFound(tier_index));
        }
        self.segments_by_tier
            .entry(tier_index)
            .or_default()
            .push(segment);
        Ok(())
    }

    /// Generates the HLS master playlist referencing all active variants.
    pub fn get_master_playlist(&self, base_url_prefix: &str) -> String {
        generate_master_playlist(&self.ladder, base_url_prefix)
    }

    /// Generates the variant media playlist for the requested tier index.
    pub fn get_variant_playlist(&self, tier_index: usize) -> Result<String> {
        if tier_index >= self.ladder.tier_count() {
            return Err(StreamingError::AbrTierNotFound(tier_index));
        }

        let segments = self
            .segments_by_tier
            .get(&tier_index)
            .map(|v| v.as_slice())
            .unwrap_or(&[]);
        Ok(generate_media_playlist(
            segments,
            DEFAULT_HLS_TARGET_DURATION_SECS,
            self.is_complete,
            0,
        ))
    }

    /// Marks the streaming transcode job as fully complete.
    pub fn mark_complete(&mut self) {
        self.is_complete = true;
    }

    /// Total count of all generated media segments across all tiers.
    pub fn total_segment_count(&self) -> usize {
        self.segments_by_tier.values().map(|v| v.len()).sum()
    }
}

/// Options for configuring an HLS transcode encoding job.
#[derive(Debug, Clone, PartialEq)]
pub struct HlsTranscodeOptions {
    /// Path to input media file.
    pub input_path: PathBuf,
    /// Streaming session identifier.
    pub session_id: String,
    /// Target ABR tier configuration.
    pub tier: AbrTier,
    /// 0-indexed tier position.
    pub tier_index: usize,
    /// Directory where segments and playlist will be written.
    pub output_dir: PathBuf,
    /// Fast seek offset in seconds.
    pub start_offset_secs: Option<f64>,
    /// Optional duration ceiling in seconds.
    pub duration_secs: Option<f64>,
    /// Video stream index.
    pub video_stream_index: Option<u32>,
    /// Audio stream index.
    pub audio_stream_index: Option<u32>,
    /// Hardware acceleration encoder flag if present (e.g. "qsv", "nvenc", "amf").
    pub hw_accel_candidate: Option<String>,
    /// Whether subtitle burn-in is required.
    pub burn_in_subtitles: bool,
}

impl HlsTranscodeOptions {
    /// Convenience constructor for configuring an HLS tier transcode job.
    pub fn new(
        input_path: impl Into<PathBuf>,
        session_id: impl Into<String>,
        tier: AbrTier,
        tier_index: usize,
        output_dir: impl Into<PathBuf>,
    ) -> Self {
        Self {
            input_path: input_path.into(),
            session_id: session_id.into(),
            tier,
            tier_index,
            output_dir: output_dir.into(),
            start_offset_secs: None,
            duration_secs: None,
            video_stream_index: None,
            audio_stream_index: None,
            hw_accel_candidate: None,
            burn_in_subtitles: false,
        }
    }

    /// Sets fast seek start offset.
    pub fn with_start_offset(mut self, offset_secs: f64) -> Self {
        self.start_offset_secs = Some(offset_secs);
        self
    }

    /// Sets duration limit.
    pub fn with_duration(mut self, duration_secs: f64) -> Self {
        self.duration_secs = Some(duration_secs);
        self
    }

    /// Sets hardware acceleration encoder candidate.
    pub fn with_hw_accel(mut self, hw_accel: impl Into<String>) -> Self {
        self.hw_accel_candidate = Some(hw_accel.into());
        self
    }
}

/// Builds strictly sanitized argument vector for FFmpeg HLS transcoding.
pub fn build_hls_transcode_args(options: &HlsTranscodeOptions) -> Result<Vec<OsString>> {
    let mut args = vec![
        sanitize_arg("-nostdin")?,
        sanitize_arg("-hide_banner")?,
        sanitize_arg("-loglevel")?,
        sanitize_arg("warning")?,
    ];

    // Fast keyframe seek before input
    if let Some(offset) = options.start_offset_secs {
        if offset > 0.0 {
            args.push(sanitize_arg("-ss")?);
            args.push(sanitize_arg(&format!("{offset:.3}"))?);
        }
    }

    // Input file argument
    args.push(sanitize_arg("-i")?);
    args.push(OsString::from(&options.input_path));

    // Optional duration limitation
    if let Some(duration) = options.duration_secs {
        if duration > 0.0 {
            args.push(sanitize_arg("-t")?);
            args.push(sanitize_arg(&format!("{duration:.3}"))?);
        }
    }

    // Track stream mapping
    let v_idx = options.video_stream_index.unwrap_or(0);
    args.push(sanitize_arg("-map")?);
    args.push(sanitize_arg(&format!("0:v:{v_idx}"))?);

    let a_idx = options.audio_stream_index.unwrap_or(0);
    args.push(sanitize_arg("-map")?);
    args.push(sanitize_arg(&format!("0:a:{a_idx}"))?);

    // Resolution scaling filter
    let w = options.tier.width;
    let h = options.tier.height;
    let scale_filter = format!("scale=w={w}:h={h}:force_original_aspect_ratio=decrease");
    args.push(sanitize_arg("-vf")?);
    args.push(sanitize_arg(&scale_filter)?);

    // Video encoder configuration
    let v_codec = if let Some(ref hw) = options.hw_accel_candidate {
        match hw.to_lowercase().as_str() {
            "nvenc" => "h264_nvenc",
            "qsv" => "h264_qsv",
            "amf" => "h264_amf",
            "vaapi" => "h264_vaapi",
            "videotoolbox" => "h264_videotoolbox",
            _ => "libx264",
        }
    } else {
        "libx264"
    };

    args.push(sanitize_arg("-c:v")?);
    args.push(sanitize_arg(v_codec)?);

    if v_codec == "libx264" {
        args.push(sanitize_arg("-preset")?);
        args.push(sanitize_arg("veryfast")?);
        args.push(sanitize_arg("-crf")?);
        args.push(sanitize_arg("22")?);
    }

    // Bitrate constraints
    let v_rate = options.tier.video_bitrate_kbps;
    args.push(sanitize_arg("-b:v")?);
    args.push(sanitize_arg(&format!("{v_rate}k"))?);
    args.push(sanitize_arg("-maxrate")?);
    args.push(sanitize_arg(&format!("{v_rate}k"))?);
    args.push(sanitize_arg("-bufsize")?);
    args.push(sanitize_arg(&format!("{}k", v_rate * 2))?);

    // Audio encoder configuration
    args.push(sanitize_arg("-c:a")?);
    args.push(sanitize_arg("aac")?);
    args.push(sanitize_arg("-b:a")?);
    args.push(sanitize_arg(&format!(
        "{}k",
        options.tier.audio_bitrate_kbps
    ))?);
    args.push(sanitize_arg("-ac")?);
    args.push(sanitize_arg("2")?);

    // 4.0-second Keyframe boundary alignment (FR-STM-003)
    args.push(sanitize_arg("-force_key_frames")?);
    args.push(sanitize_arg("expr:gte(t,n_forced*4)")?);

    // HLS segmenting flags
    args.push(sanitize_arg("-f")?);
    args.push(sanitize_arg("hls")?);
    args.push(sanitize_arg("-hls_time")?);
    args.push(sanitize_arg("4")?);
    args.push(sanitize_arg("-hls_playlist_type")?);
    args.push(sanitize_arg("event")?);
    args.push(sanitize_arg("-hls_segment_type")?);
    args.push(sanitize_arg("fmp4")?);

    let segment_pattern = options
        .output_dir
        .join(format!("stream_{}", options.tier_index))
        .join("segment_%03d.m4s");
    args.push(sanitize_arg("-hls_segment_filename")?);
    args.push(OsString::from(&segment_pattern));

    let playlist_file = options
        .output_dir
        .join(format!("stream_{}", options.tier_index))
        .join("index.m3u8");
    args.push(OsString::from(&playlist_file));

    Ok(args)
}
