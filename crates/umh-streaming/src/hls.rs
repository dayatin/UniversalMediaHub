//! HLS Stream Session coordinator and multi-bitrate segmenter arguments builder (`FR-STM-002`, `FR-STM-003`, `FR-STM-004`).
//!
//! Enforces:
//! - 4.0-second keyframe alignment (`-force_key_frames "expr:gte(t,n_forced*4)"` and `-hls_time 4`).
//! - Fragmented MP4 segmenting (`-hls_segment_type fmp4`).
//! - RFC 8216 playlist generation across source-capped ABR tiers.

#![forbid(unsafe_code)]

use crate::abr::{
    generate_master_playlist, generate_media_playlist, AbrLadder, AbrTier, HlsSegment,
    DEFAULT_CMAF_INIT_FILENAME, DEFAULT_HLS_TARGET_DURATION_SECS,
};
use crate::error::{Result, StreamingError};
use crate::hwaccel::{resolved_vaapi_device, ToneMappingAlgorithm};
use crate::matrix::normalize_video_codec;
use crate::supervisor::sanitize_arg;
use crate::transcode::{
    build_hdr_to_sdr_filter_chain, push_sdr_colorimetry_args, requires_hdr_to_sdr,
};
use std::collections::HashMap;
use std::ffi::OsString;
use std::path::PathBuf;
use umh_media::taxonomy::HdrFormat;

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
    /// Source HDR format; non-SDR enables HDR->SDR tone-mapping filters & BT.709 tags.
    pub source_hdr: HdrFormat,
    /// Tone-mapping curve applied when `source_hdr != HdrFormat::Sdr`.
    pub tone_mapping: ToneMappingAlgorithm,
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
            source_hdr: HdrFormat::Sdr,
            tone_mapping: ToneMappingAlgorithm::Hable,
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

    /// Enables HDR to SDR tone-mapping filter stages and BT.709 output colorimetry metadata.
    pub fn with_hdr_to_sdr(
        mut self,
        source_hdr: HdrFormat,
        tone_mapping: ToneMappingAlgorithm,
    ) -> Self {
        self.source_hdr = source_hdr;
        self.tone_mapping = tone_mapping;
        self
    }
}

/// Builds strictly sanitized argument vector for FFmpeg HLS transcoding.
pub fn build_hls_transcode_args(options: &HlsTranscodeOptions) -> Result<Vec<OsString>> {
    let is_vaapi = options
        .hw_accel_candidate
        .as_deref()
        .is_some_and(|hw| hw.eq_ignore_ascii_case("vaapi"));

    let mut args = vec![
        sanitize_arg("-nostdin")?,
        sanitize_arg("-hide_banner")?,
        sanitize_arg("-loglevel")?,
        sanitize_arg("warning")?,
    ];

    if is_vaapi {
        args.push(sanitize_arg("-vaapi_device")?);
        args.push(sanitize_arg(&resolved_vaapi_device())?);
        args.push(sanitize_arg("-hwaccel")?);
        args.push(sanitize_arg("vaapi")?);
    }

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

    // Resolution scaling + optional HDR->SDR tone-mapping filter chain
    let w = options.tier.width;
    let h = options.tier.height;
    let mut vf_parts = vec![format!(
        "scale=w={w}:h={h}:force_original_aspect_ratio=decrease"
    )];
    let hdr_tonemap_active = requires_hdr_to_sdr(options.source_hdr);
    if hdr_tonemap_active {
        vf_parts.extend(build_hdr_to_sdr_filter_chain(
            options.source_hdr,
            options.tone_mapping,
        ));
    }
    if is_vaapi {
        vf_parts.push("format=nv12".to_string());
        vf_parts.push("hwupload".to_string());
    }
    args.push(sanitize_arg("-vf")?);
    args.push(sanitize_arg(&vf_parts.join(","))?);

    if hdr_tonemap_active {
        push_sdr_colorimetry_args(&mut args)?;
    }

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

    // HLS CMAF (fMP4) segmenting flags
    args.push(sanitize_arg("-f")?);
    args.push(sanitize_arg("hls")?);
    args.push(sanitize_arg("-hls_time")?);
    args.push(sanitize_arg("4")?);
    args.push(sanitize_arg("-hls_playlist_type")?);
    args.push(sanitize_arg("event")?);
    args.push(sanitize_arg("-hls_segment_type")?);
    args.push(sanitize_arg("fmp4")?);
    args.push(sanitize_arg("-hls_fmp4_init_filename")?);
    args.push(sanitize_arg(DEFAULT_CMAF_INIT_FILENAME)?);
    args.push(sanitize_arg("-hls_flags")?);
    args.push(sanitize_arg("independent_segments")?);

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

/// Options for lossless CMAF (`fMP4`) HLS DirectStream remuxing (`Subphase 4.2.1`).
///
/// Copies native HEVC, AV1, VP9, or H.264 video bitstreams cleanly into `.m4s` + `init.mp4`
/// segments so WebCodecs/MSE browsers avoid video re-encoding across MKV/MOV sources.
#[derive(Debug, Clone, PartialEq)]
pub struct HlsDirectStreamCmafOptions {
    /// Path to input media file.
    pub input_path: PathBuf,
    /// Streaming session identifier.
    pub session_id: String,
    /// Normalized source video codec (`"hevc"`, `"av1"`, `"h264"`, etc.).
    pub source_video_codec: String,
    /// Root scratch directory where `stream_0/index.m3u8`, `init.mp4`, and `.m4s` segments are written.
    pub output_dir: PathBuf,
    /// Optional fast seek offset in seconds.
    pub start_offset_secs: Option<f64>,
    /// Video stream index (default `0`).
    pub video_stream_index: Option<u32>,
    /// Audio stream index (default `0`).
    pub audio_stream_index: Option<u32>,
    /// Copy source audio stream losslessly (`true`) or transcode incompatible audio to AAC stereo (`false`).
    pub copy_audio: bool,
    /// Audio bitrate in kbps when `copy_audio == false`.
    pub audio_bitrate_kbps: u32,
}

impl HlsDirectStreamCmafOptions {
    /// Constructs lossless CMAF DirectStream remux options for `stream_0`.
    pub fn new(
        input_path: impl Into<PathBuf>,
        session_id: impl Into<String>,
        source_video_codec: impl Into<String>,
        output_dir: impl Into<PathBuf>,
    ) -> Self {
        Self {
            input_path: input_path.into(),
            session_id: session_id.into(),
            source_video_codec: source_video_codec.into(),
            output_dir: output_dir.into(),
            start_offset_secs: None,
            video_stream_index: None,
            audio_stream_index: None,
            copy_audio: true,
            audio_bitrate_kbps: 192,
        }
    }

    /// Transcodes incompatible audio streams to stereo AAC while preserving lossless video copy.
    pub fn with_audio_transcode(mut self, bitrate_kbps: u32) -> Self {
        self.copy_audio = false;
        self.audio_bitrate_kbps = bitrate_kbps.max(64);
        self
    }
}

/// Builds sanitized FFmpeg arguments for CMAF (`fMP4`) DirectStream HLS packaging (`HEVC`/`AV1`/`H.264`).
pub fn build_hls_direct_stream_cmaf_args(
    options: &HlsDirectStreamCmafOptions,
) -> Result<Vec<OsString>> {
    let mut args = vec![
        sanitize_arg("-nostdin")?,
        sanitize_arg("-hide_banner")?,
        sanitize_arg("-loglevel")?,
        sanitize_arg("warning")?,
    ];

    if let Some(offset) = options.start_offset_secs {
        if offset > 0.0 {
            args.push(sanitize_arg("-ss")?);
            args.push(sanitize_arg(&format!("{offset:.3}"))?);
        }
    }

    args.push(sanitize_arg("-i")?);
    args.push(OsString::from(&options.input_path));

    let v_idx = options.video_stream_index.unwrap_or(0);
    args.push(sanitize_arg("-map")?);
    args.push(sanitize_arg(&format!("0:v:{v_idx}"))?);

    let a_idx = options.audio_stream_index.unwrap_or(0);
    args.push(sanitize_arg("-map")?);
    args.push(sanitize_arg(&format!("0:a:{a_idx}?"))?);

    // Lossless video copy (zero video transcode)
    args.push(sanitize_arg("-c:v")?);
    args.push(sanitize_arg("copy")?);

    // Ensure HEVC streams use the Apple/MSE-compatible `hvc1` sample entry tag inside CMAF fMP4
    if normalize_video_codec(&options.source_video_codec) == "hevc" {
        args.push(sanitize_arg("-tag:v")?);
        args.push(sanitize_arg("hvc1")?);
    }

    if options.copy_audio {
        args.push(sanitize_arg("-c:a")?);
        args.push(sanitize_arg("copy")?);
    } else {
        args.push(sanitize_arg("-c:a")?);
        args.push(sanitize_arg("aac")?);
        args.push(sanitize_arg("-ac")?);
        args.push(sanitize_arg("2")?);
        args.push(sanitize_arg("-b:a")?);
        args.push(sanitize_arg(&format!("{}k", options.audio_bitrate_kbps))?);
    }

    args.push(sanitize_arg("-movflags")?);
    args.push(sanitize_arg("+frag_keyframe+empty_moov+default_base_moof")?);
    args.push(sanitize_arg("-f")?);
    args.push(sanitize_arg("hls")?);
    args.push(sanitize_arg("-hls_time")?);
    args.push(sanitize_arg("4")?);
    args.push(sanitize_arg("-hls_playlist_type")?);
    args.push(sanitize_arg("event")?);
    args.push(sanitize_arg("-hls_segment_type")?);
    args.push(sanitize_arg("fmp4")?);
    args.push(sanitize_arg("-hls_fmp4_init_filename")?);
    args.push(sanitize_arg(DEFAULT_CMAF_INIT_FILENAME)?);
    args.push(sanitize_arg("-hls_flags")?);
    args.push(sanitize_arg("independent_segments")?);

    let stream_dir = options.output_dir.join("stream_0");
    let segment_pattern = stream_dir.join("segment_%03d.m4s");
    args.push(sanitize_arg("-hls_segment_filename")?);
    args.push(OsString::from(&segment_pattern));

    let playlist_file = stream_dir.join("index.m3u8");
    args.push(OsString::from(&playlist_file));

    Ok(args)
}
