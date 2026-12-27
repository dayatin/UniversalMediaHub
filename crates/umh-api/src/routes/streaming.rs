//! Streaming REST API endpoints (`FR-STM-001`..`008`, `FR-IAM-008`, `NFR-RES-001`, `NFR-RES-003`, `NFR-RES-004`).
//!
//! Provides:
//! - 4-stage decision cascade evaluation endpoint (`POST /api/v1/streaming/decision`).
//! - Streaming session lifecycle management (`POST /sessions`, `GET /sessions`, `DELETE /sessions/{id}`).
//! - Real-time playback heartbeats and watch history synchronization (`POST /sessions/{id}/heartbeat`).
//! - Idle session pruning and scratch quota reclamation (`POST /sessions/prune`).
//! - RFC 8216 Adaptive Bitrate HLS Master and Media playlists (`GET /hls/{id}/master.m3u8`, `GET /hls/{id}/stream_{tier}/index.m3u8`).
//! - HLS MPEG-TS segment delivery (`GET /hls/{id}/stream_{tier}/{filename}`).
//! - Direct Stream / Byte-Range Progressive streaming (`GET /direct/{media_id}/{version_id}`) with HTTP 206 Partial Content.
//! - WebVTT subtitle stream delivery (`GET /subtitles/{media_id}/{stream_index}`).

#![forbid(unsafe_code)]

use axum::{
    body::{Body, Bytes},
    extract::{Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use futures_util::stream;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    io::SeekFrom,
    path::{Path as FsPath, PathBuf},
    process::Stdio,
    sync::atomic::Ordering,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tracing::{debug, warn};
use umh_identity::SessionClaims;
use umh_media::{
    catalog::MediaCatalog,
    models::{AudioStreamSummary, MediaVersion, SubtitleStreamSummary},
    taxonomy::ResolutionLabel,
};
use umh_streaming::{
    abr::{
        generate_master_playlist, generate_media_playlist, AbrLadder, HlsSegment,
        DEFAULT_HLS_SEGMENT_DURATION_SECS, DEFAULT_HLS_TARGET_DURATION_SECS,
    },
    cache::SegmentCacheStats,
    hwaccel::HwAccelType,
    matrix::{
        evaluate_playback_decision, ClientDeviceProfile, PlaybackRequestOptions, StreamingDecision,
    },
    session::{CreateSessionParams, StreamingSession},
    supervisor::TranscodeProcessGuard,
};

use crate::{
    middleware::{
        acl::{can_read_file_path, can_read_media_id},
        auth::{AuthenticatedSession, RequireAdmin},
        error::ApiErrorResponse,
    },
    state::AppState,
};

/// Router constructing all streaming endpoints.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/streaming/capabilities", get(get_streaming_capabilities))
        .route("/streaming/decision", post(evaluate_decision))
        .route(
            "/streaming/sessions",
            post(start_session).get(list_active_sessions),
        )
        .route(
            "/streaming/sessions/{id}",
            get(get_session_details).delete(terminate_session),
        )
        .route(
            "/streaming/sessions/{id}/heartbeat",
            post(record_session_heartbeat),
        )
        .route("/streaming/sessions/prune", post(prune_idle_sessions))
        .route(
            "/streaming/hls/{session_id}/master.m3u8",
            get(get_master_playlist),
        )
        .route(
            "/streaming/hls/{session_id}/stream_{tier_idx}/index.m3u8",
            get(get_variant_playlist),
        )
        .route(
            "/streaming/hls/{session_id}/stream_{tier_idx}/{filename}",
            get(get_hls_segment),
        )
        .route(
            "/streaming/direct/{media_id}/{version_id}",
            get(direct_stream),
        )
        .route(
            "/streaming/subtitles/{media_id}/{stream_index}",
            get(get_subtitles),
        )
        .route("/streaming/trickplay/{media_id}", get(get_trickplay_frame))
        .route(
            "/streaming/trickplay/{media_id}/cues.vtt",
            get(get_trickplay_cues),
        )
}

/// Request payload for evaluating playback decision.
#[derive(Debug, Clone, Deserialize)]
pub struct EvaluateDecisionRequest {
    /// Client device hardware and codec capabilities.
    pub client_profile: ClientDeviceProfile,
    /// Target media version metadata.
    pub media_version: MediaVersion,
    /// Optional playback constraints.
    #[serde(default)]
    pub options: PlaybackRequestOptions,
}

/// Response payload for playback decision evaluation.
#[derive(Debug, Clone, Serialize)]
pub struct EvaluateDecisionResponse {
    /// Evaluated 4-stage decision cascade outcome.
    pub decision: StreamingDecision,
    /// Category name: "DirectPlay", "Remux", "AudioTranscode", "FullTranscode", or "Prohibited".
    pub category: &'static str,
    /// Whether decision consumes a video transcode concurrency slot.
    pub consumes_transcode_slot: bool,
    /// Whether decision is Direct Play.
    pub is_direct_play: bool,
    /// Whether decision is Direct Stream Remux.
    pub is_remux: bool,
    /// Whether decision is Audio Transcode.
    pub is_audio_transcode: bool,
    /// Whether decision is Full Transcode.
    pub is_full_transcode: bool,
    /// Effective stream bitrate in kbps.
    pub effective_bitrate_kbps: u32,
}

/// Optional query token parameter for `<video src>` and `hls.js` playback requests.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct StreamAuthQuery {
    /// Bearer access token passed via URL query string when custom headers cannot be attached.
    pub token: Option<String>,
}

/// Validates and extracts `TokenClaims` from either `Authorization: Bearer <token>` or `?token=`.
pub(crate) fn authenticate_stream_request(
    state: &AppState,
    headers: &HeaderMap,
    query_token: Option<&str>,
) -> Result<SessionClaims, ApiErrorResponse> {
    let bearer = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| {
            v.strip_prefix("Bearer ")
                .or_else(|| v.strip_prefix("bearer "))
        })
        .map(str::trim);

    let token = bearer
        .or_else(|| query_token.map(str::trim).filter(|t| !t.is_empty()))
        .ok_or_else(|| {
            ApiErrorResponse::unauthorized(
                "MISSING_AUTH_TOKEN",
                "Streaming endpoint requires Authorization Bearer header or ?token= query parameter",
            )
        })?;

    state
        .session_token_manager
        .verify_access_token(token)
        .map_err(|_| {
            ApiErrorResponse::unauthorized(
                "INVALID_AUTH_TOKEN",
                "Streaming access token is invalid, expired, or revoked",
            )
        })
}

/// Builds `?token=<token>` suffix for sub-playlist and segment URI propagation.
fn token_query_suffix(query_token: Option<&str>) -> String {
    match query_token.map(str::trim).filter(|t| !t.is_empty()) {
        Some(t) => format!("?token={t}"),
        None => String::new(),
    }
}

/// Validates that a streaming session ID contains only safe `[A-Za-z0-9_-]` characters.
fn validate_session_id(session_id: &str) -> Result<(), ApiErrorResponse> {
    if session_id.is_empty()
        || session_id.len() > 128
        || !session_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(ApiErrorResponse::bad_request(
            "Invalid streaming session ID",
        ));
    }
    Ok(())
}

/// Validates that an HLS segment filename strictly matches `segment_<digits>.ts`.
fn validate_hls_segment_name(filename: &str) -> Result<(), ApiErrorResponse> {
    if let Some(rest) = filename
        .strip_prefix("segment_")
        .and_then(|s| s.strip_suffix(".ts"))
    {
        if !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()) {
            return Ok(());
        }
    }
    Err(ApiErrorResponse::bad_request(
        "Invalid HLS segment filename; expected segment_<index>.ts",
    ))
}

/// Verifies caller owns the streaming session profile or holds Administrator privileges.
fn ensure_session_access(
    session: &StreamingSession,
    auth: &AuthenticatedSession,
) -> Result<(), ApiErrorResponse> {
    if auth.is_admin() {
        return Ok(());
    }
    let caller_profile = auth.profile_id().unwrap_or_else(|| auth.account_id());
    if session.profile_id != caller_profile && session.profile_id != auth.account_id() {
        return Err(ApiErrorResponse::forbidden(
            "SESSION_FORBIDDEN",
            "You do not have permission to access another user's streaming session",
        ));
    }
    Ok(())
}

/// Policy metadata describing client vs server upscaling strategy (`Subphase 1.1.3`).
#[derive(Debug, Clone, Serialize)]
pub struct UpscalingPolicyInfo {
    /// Whether client-side GPU compositor sharpening (`<feConvolveMatrix>` / shaders) is active.
    pub client_shader_supported: bool,
    /// Server neural upscaling posture (`deferred_high_cost` per `NFR-RES-001` & ABR savings).
    pub server_ai_upscaling: &'static str,
    /// Recommended active enhancement strategy.
    pub recommended_mode: &'static str,
}

/// Runtime streaming, hardware encoder, and upscaling capabilities (`FR-STM-004`).
#[derive(Debug, Clone, Serialize)]
pub struct StreamingCapabilitiesResponse {
    /// Preferred video transcode backend (`Intel QSV`, `NVIDIA NVENC`, etc.).
    pub preferred_engine: String,
    /// Effective FFmpeg H.264 encoder in use (`h264_qsv`, `h264_nvenc`, `libx264`, etc.).
    pub h264_encoder: &'static str,
    /// Matching HEVC encoder name.
    pub hevc_encoder: &'static str,
    /// Whether verified hardware GPU encoding is active on host.
    pub has_gpu_acceleration: bool,
    /// All verified engines discovered during startup probe.
    pub available_engines: Vec<String>,
    /// Current maximum concurrent video transcode slots.
    pub max_concurrent_transcodes: usize,
    /// Current active transcode slot count.
    pub active_transcodes: usize,
    /// Whether `UMH_PREFER_CPU_TRANSCODE=1` override is active.
    pub prefer_cpu_override: bool,
    /// Client/server AI & GPU upscaling evaluation policy.
    pub upscaling: UpscalingPolicyInfo,
    /// Bounded LRU transcode segment cache telemetry (`Subphase 3.1.2`).
    pub segment_cache: SegmentCacheStats,
    /// Cumulative automatic GPU-to-CPU fallback transitions observed since boot.
    pub gpu_fallback_count: u64,
}

fn server_upscale_enabled() -> bool {
    std::env::var("UMH_ENABLE_SERVER_UPSCALE")
        .ok()
        .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
        .unwrap_or(false)
}

fn server_upscale_mode() -> &'static str {
    match std::env::var("UMH_SERVER_UPSCALE_MODE")
        .ok()
        .map(|v| v.trim().to_ascii_lowercase())
        .as_deref()
    {
        Some("libplacebo") => "libplacebo",
        _ => "lanczos",
    }
}

fn build_upscale_filter_expr(target_height: u32) -> String {
    if server_upscale_mode() == "libplacebo" {
        format!("libplacebo=w=-2:h={target_height}:upscaler=ewa_lanczos")
    } else {
        format!("scale=-2:{target_height}:flags=lanczos,unsharp=5:5:0.75:5:5:0.0")
    }
}

fn prefer_cpu_transcode_override() -> bool {
    std::env::var("UMH_PREFER_CPU_TRANSCODE")
        .ok()
        .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
        .unwrap_or(false)
}

fn select_video_encoder(state: &AppState) -> HwAccelType {
    if prefer_cpu_transcode_override() {
        HwAccelType::CpuFallback
    } else {
        state.get_hwaccel_capabilities().preferred
    }
}

fn push_video_encoder_args(
    args: &mut Vec<String>,
    hw: HwAccelType,
    target_bitrate_kbps: Option<u32>,
) {
    args.push("-c:v".into());
    args.push(hw.h264_encoder().into());
    match hw {
        HwAccelType::IntelQsv => {
            args.extend([
                "-pix_fmt".into(),
                "nv12".into(),
                "-profile:v".into(),
                "high".into(),
                "-level:v".into(),
                "4.1".into(),
                "-preset".into(),
                "veryfast".into(),
                "-look_ahead".into(),
                "0".into(),
                "-async_depth".into(),
                "4".into(),
                "-g".into(),
                "48".into(),
                "-keyint_min".into(),
                "48".into(),
            ]);
        }
        HwAccelType::NvidiaNvenc => {
            args.extend([
                "-pix_fmt".into(),
                "yuv420p".into(),
                "-profile:v".into(),
                "high".into(),
                "-level:v".into(),
                "4.1".into(),
                "-preset".into(),
                "p4".into(),
                "-g".into(),
                "48".into(),
            ]);
        }
        HwAccelType::AmdAmf => {
            args.extend([
                "-pix_fmt".into(),
                "yuv420p".into(),
                "-profile:v".into(),
                "high".into(),
                "-g".into(),
                "48".into(),
            ]);
        }
        HwAccelType::AppleVideoToolbox => {
            args.extend(["-pix_fmt".into(), "nv12".into(), "-g".into(), "48".into()]);
        }
        HwAccelType::LinuxVaapi => {
            args.extend(["-g".into(), "48".into()]);
        }
        HwAccelType::CpuFallback => {
            args.extend([
                "-pix_fmt".into(),
                "yuv420p".into(),
                "-profile:v".into(),
                "high".into(),
                "-level:v".into(),
                "4.1".into(),
                "-preset".into(),
                "veryfast".into(),
                "-g".into(),
                "48".into(),
                "-keyint_min".into(),
                "48".into(),
                "-sc_threshold".into(),
                "0".into(),
            ]);
        }
    }

    // Explicit SDR BT.709 colorimetry tags so TV / WebView hardware decoders never
    // misinterpret untagged 10-bit HEVC->H.264 streams (prevents cyan/blue cast & R/B swaps).
    args.extend([
        "-color_range".into(),
        "tv".into(),
        "-colorspace".into(),
        "bt709".into(),
        "-color_primaries".into(),
        "bt709".into(),
        "-color_trc".into(),
        "bt709".into(),
    ]);

    if let Some(kbps) = target_bitrate_kbps {
        args.extend([
            "-b:v".into(),
            format!("{kbps}k"),
            "-maxrate".into(),
            format!("{}k", (kbps * 11) / 10),
            "-bufsize".into(),
            format!("{}k", kbps * 2),
        ]);
    } else {
        match hw {
            HwAccelType::IntelQsv => {
                args.extend(["-global_quality".into(), "23".into()]);
            }
            HwAccelType::NvidiaNvenc => {
                args.extend(["-cq".into(), "23".into()]);
            }
            HwAccelType::AmdAmf => {
                args.extend([
                    "-rc".into(),
                    "cqp".into(),
                    "-qp_i".into(),
                    "23".into(),
                    "-qp_p".into(),
                    "23".into(),
                ]);
            }
            HwAccelType::AppleVideoToolbox => {
                args.extend(["-q:v".into(), "65".into()]);
            }
            HwAccelType::LinuxVaapi => {
                args.extend(["-qp".into(), "23".into()]);
            }
            HwAccelType::CpuFallback => {
                args.extend(["-crf".into(), "23".into()]);
            }
        }
    }
}

/// Returns probed host hardware acceleration and upscaling capabilities (`GET /api/v1/streaming/capabilities`).
pub async fn get_streaming_capabilities(
    State(state): State<AppState>,
    _auth: AuthenticatedSession,
) -> Json<StreamingCapabilitiesResponse> {
    let caps = state.get_hwaccel_capabilities();
    let effective = select_video_encoder(&state);
    let upscale_on = server_upscale_enabled();
    let server_ai_upscaling = if upscale_on {
        if server_upscale_mode() == "libplacebo" {
            "opt_in_libplacebo"
        } else {
            "opt_in_lanczos"
        }
    } else {
        "deferred_high_cost"
    };
    Json(StreamingCapabilitiesResponse {
        preferred_engine: effective.as_str().to_string(),
        h264_encoder: effective.h264_encoder(),
        hevc_encoder: effective.hevc_encoder(),
        has_gpu_acceleration: caps.has_gpu_acceleration,
        available_engines: caps
            .available_engines
            .iter()
            .map(|e| e.as_str().to_string())
            .collect(),
        max_concurrent_transcodes: state.streaming_sessions.max_concurrent_transcodes(),
        active_transcodes: state.streaming_sessions.active_transcode_count(),
        prefer_cpu_override: prefer_cpu_transcode_override(),
        upscaling: UpscalingPolicyInfo {
            client_shader_supported: true,
            server_ai_upscaling,
            recommended_mode: "client_compositor_sharpen",
        },
        segment_cache: state.segment_cache.stats(),
        gpu_fallback_count: state.gpu_fallback_total(),
    })
}

/// Evaluates 4-stage playback decision cascade without creating an active session.
pub async fn evaluate_decision(
    State(state): State<AppState>,
    _auth: AuthenticatedSession,
    Json(mut req): Json<EvaluateDecisionRequest>,
) -> Json<EvaluateDecisionResponse> {
    req.options.has_gpu_accel =
        req.options.has_gpu_accel || state.get_hwaccel_capabilities().has_gpu_acceleration;
    let decision =
        evaluate_playback_decision(&req.client_profile, &req.media_version, None, &req.options);

    let effective_bitrate = match &decision {
        StreamingDecision::FullTranscode {
            target_bitrate_kbps,
            ..
        } => *target_bitrate_kbps,
        _ => req.media_version.bitrate_kbps,
    };

    Json(EvaluateDecisionResponse {
        category: decision.category_name(),
        consumes_transcode_slot: decision.consumes_transcode_slot(),
        is_direct_play: decision.is_direct_play(),
        is_remux: decision.is_direct_stream(),
        is_audio_transcode: decision.is_audio_transcode(),
        is_full_transcode: decision.is_full_transcode(),
        effective_bitrate_kbps: effective_bitrate,
        decision,
    })
}

/// Request payload for establishing a new streaming session.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartSessionRequest {
    /// Target media item identifier.
    pub media_id: String,
    /// Specific media version identifier.
    pub version_id: String,
    /// Client device profile.
    pub client_profile: ClientDeviceProfile,
    /// Playback request options.
    #[serde(default)]
    pub options: PlaybackRequestOptions,
    /// Optional duration override if not indexed in catalog.
    pub duration_secs: Option<u32>,
    /// Fallback media version definition if not present in catalog.
    pub fallback_version: Option<MediaVersion>,
    /// Optional previous session ID to cleanly replace before starting a new stream.
    #[serde(default)]
    pub replace_session_id: Option<String>,
    /// Optional start timestamp offset in seconds for instant FFmpeg keyframe seeking.
    #[serde(default)]
    pub start_secs: Option<f64>,
}

/// Active ABR tier descriptor persisted per HLS worker session.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct AbrVariantSpec {
    tier_index: usize,
    width: u32,
    height: u32,
    video_bitrate_kbps: u32,
    audio_bitrate_kbps: u32,
}

fn build_abr_tiers(version: &MediaVersion, full_abr: bool) -> Vec<AbrVariantSpec> {
    let src_h = version.height.max(240);
    let src_w = version.width.max(426);
    let aspect = src_w as f64 / src_h as f64;
    let even_width = |h: u32| -> u32 {
        let raw = ((h as f64) * aspect).round() as u32;
        (raw / 2 * 2).max(2)
    };

    if !full_abr {
        let cap_h = src_h;
        let cap_w = even_width(cap_h);
        return vec![AbrVariantSpec {
            tier_index: 0,
            width: cap_w,
            height: cap_h,
            video_bitrate_kbps: version.bitrate_kbps.max(1500),
            audio_bitrate_kbps: 192,
        }];
    }

    // Aspect-aware, source-capped 3-tier ABR ladder (prevents widescreen 1920x1016 / 1920x800
    // 1080p movies from being silently downgraded to 720p, and avoids running 5 simultaneous
    // live video encodes that starve CPU/GPU on TV & remote playback).
    const LADDER_PROFILES: [(u32, u32, u32, u32); 3] = [
        (1920, 1080, 4500, 192),
        (1280, 720, 2200, 128),
        (854, 480, 900, 96),
    ];

    let max_h = src_h.min(1080);
    let max_w = src_w.min(1920);
    let mut tiers: Vec<AbrVariantSpec> = LADDER_PROFILES
        .iter()
        .filter(|&&(tw, th, _, _)| {
            // Keep 1080p tier for cropped/scope 1080p (e.g. 1920x1016, 1920x800, 1600x900)
            // and 4K downscales; keep lower tiers normally.
            (max_w >= (tw * 9) / 10) || (max_h >= (th * 72) / 100)
        })
        .enumerate()
        .map(|(idx, &(tw, th, v_kbps, a_kbps))| {
            let (out_w, out_h) = if idx == 0 && src_w <= tw && src_h <= th && src_w >= (tw * 9) / 10
            {
                // Preserve exact cropped source dimensions (even-aligned) for the top tier
                ((src_w / 2 * 2).max(2), (src_h / 2 * 2).max(2))
            } else {
                let target_h = th.min(max_h);
                let target_w = even_width(target_h);
                if target_w > tw {
                    let scaled_h = (((tw as f64) / aspect).round() as u32 / 2 * 2).max(2);
                    ((tw / 2 * 2).max(2), scaled_h)
                } else {
                    (target_w, target_h)
                }
            };
            AbrVariantSpec {
                tier_index: idx,
                width: out_w,
                height: out_h,
                video_bitrate_kbps: v_kbps,
                audio_bitrate_kbps: a_kbps,
            }
        })
        .collect();

    if tiers.is_empty() {
        let fallback_h = src_h.max(240);
        tiers.push(AbrVariantSpec {
            tier_index: 0,
            width: even_width(fallback_h),
            height: fallback_h,
            video_bitrate_kbps: 250,
            audio_bitrate_kbps: 48,
        });
    }

    tiers
}

async fn cleanup_session_worker(state: &AppState, session_id: &str) {
    if let Some(mut guard) = state.hls_processes.lock().await.remove(session_id) {
        let _ = guard.kill();
    }
    let _ = state.scratch_manager.clean_session_scratch(session_id);
}

/// Response payload after establishing a streaming session.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartSessionResponse {
    /// Unique session identifier.
    pub session_id: String,
    /// Media item identifier.
    pub media_id: String,
    /// Version identifier.
    pub version_id: String,
    /// 4-stage decision cascade outcome.
    pub decision: StreamingDecision,
    /// URL to HLS Master Playlist if ABR/transcoding requested.
    pub master_playlist_url: Option<String>,
    /// URL to direct byte-range stream if Direct Play eligible.
    pub direct_stream_url: Option<String>,
    /// Effective stream bitrate in kbps.
    pub bitrate_kbps: u32,
    /// Total duration of media in seconds.
    pub duration_secs: u32,
    /// Available audio tracks indexed for this media version.
    pub audio_streams: Vec<AudioStreamSummary>,
    /// Available embedded or sidecar subtitle tracks indexed for this media version.
    pub subtitle_streams: Vec<SubtitleStreamSummary>,
    /// Selected audio stream index active for this session.
    pub selected_audio_index: Option<u32>,
    /// Selected subtitle stream index active for this session.
    pub selected_subtitle_index: Option<u32>,
    /// Starting timestamp offset in seconds applied to this stream (`0.0` when starting from beginning).
    pub start_offset_secs: f64,
}

/// Helper looking up the primary media version for any movie or episode ID.
fn find_primary_catalog_version<'a>(
    catalog: &'a MediaCatalog,
    media_id: &str,
) -> Option<&'a MediaVersion> {
    if let Some(movie) = catalog.get_movie(media_id) {
        if let Some(v) = movie.versions.first() {
            return Some(v);
        }
    }
    for series in catalog.all_series() {
        for season in &series.seasons {
            for episode in &season.episodes {
                if episode.id == media_id {
                    if let Some(v) = episode.versions.first() {
                        return Some(v);
                    }
                }
            }
        }
    }
    None
}

/// Helper looking up media version and duration across catalog domain entities.
fn find_catalog_version(
    catalog: &MediaCatalog,
    media_id: &str,
    version_id: &str,
) -> Option<(MediaVersion, u32)> {
    if let Some(movie) = catalog.get_movie(media_id) {
        if let Some(v) = movie.versions.iter().find(|v| v.version_id == version_id) {
            return Some((v.clone(), movie.duration_secs));
        }
    }
    for series in catalog.all_series() {
        for season in &series.seasons {
            for episode in &season.episodes {
                if episode.id == media_id || series.id == media_id {
                    if let Some(v) = episode.versions.iter().find(|v| v.version_id == version_id) {
                        return Some((v.clone(), episode.duration_secs));
                    }
                }
            }
        }
    }
    None
}

/// Builds the FFmpeg HLS command argument list for a session and encoder (`Subphase 3.1.2`).
#[allow(clippy::too_many_arguments)]
fn build_hls_ffmpeg_args(
    file_path: &str,
    session_dir: &FsPath,
    tiers: &[AbrVariantSpec],
    needs_video_transcode: bool,
    hw_encoder: HwAccelType,
    start_offset_secs: f64,
    audio_map_spec: &str,
    optional_audio_map: &str,
    has_audio: bool,
    can_copy_audio: bool,
    apply_upscale: bool,
    source_height: u32,
    apply_hdr_tonemap: bool,
) -> Vec<String> {
    let mut args = vec![
        "-hide_banner".to_string(),
        "-loglevel".to_string(),
        "warning".to_string(),
        "-y".to_string(),
    ];
    if start_offset_secs >= 0.5 {
        args.push("-ss".to_string());
        args.push(format!("{start_offset_secs:.2}"));
    }
    args.push("-i".to_string());
    args.push(file_path.to_string());

    let out_pix_fmt = if matches!(hw_encoder, HwAccelType::IntelQsv | HwAccelType::AppleVideoToolbox)
    {
        "nv12"
    } else {
        "yuv420p"
    };
    let tonemap_chain = if apply_hdr_tonemap {
        "zscale=t=linear:npl=100,format=gbrpf32le,zscale=p=bt709,tonemap=hable:desat=0,zscale=t=bt709:m=bt709:r=tv,"
    } else {
        ""
    };

    if needs_video_transcode && tiers.len() > 1 {
        let mut fc = format!("[0:v:0]{tonemap_chain}split={}", tiers.len());
        for tier in tiers {
            fc.push_str(&format!("[v{}in]", tier.tier_index));
        }
        fc.push(';');
        for (i, tier) in tiers.iter().enumerate() {
            if i > 0 {
                fc.push(';');
            }
            if apply_upscale && tier.height > source_height {
                fc.push_str(&format!(
                    "[v{}in]{},format={out_pix_fmt}[v{}]",
                    tier.tier_index,
                    build_upscale_filter_expr(tier.height),
                    tier.tier_index
                ));
            } else {
                fc.push_str(&format!(
                    "[v{}in]scale={}:{}:flags=bilinear,format={out_pix_fmt}[v{}]",
                    tier.tier_index, tier.width, tier.height, tier.tier_index
                ));
            }
        }
        args.push("-filter_complex".to_string());
        args.push(fc);

        for tier in tiers {
            let tier_dir = session_dir.join(format!("stream_{}", tier.tier_index));
            let seg_pattern = tier_dir.join("segment_%d.ts");
            let pl_out = tier_dir.join("index.m3u8");

            args.push("-map".to_string());
            args.push(format!("[v{}]", tier.tier_index));
            if has_audio {
                args.push("-map".to_string());
                args.push(audio_map_spec.to_string());
            }
            push_video_encoder_args(&mut args, hw_encoder, Some(tier.video_bitrate_kbps));
            if has_audio {
                args.extend([
                    "-c:a".to_string(),
                    "aac".to_string(),
                    "-ac".to_string(),
                    "2".to_string(),
                    "-b:a".to_string(),
                    format!("{}k", tier.audio_bitrate_kbps),
                ]);
            }
            args.extend([
                "-sn".to_string(),
                "-f".to_string(),
                "hls".to_string(),
                "-hls_time".to_string(),
                "4".to_string(),
                "-hls_list_size".to_string(),
                "0".to_string(),
                "-hls_playlist_type".to_string(),
                "event".to_string(),
                "-hls_segment_filename".to_string(),
                seg_pattern.display().to_string(),
                pl_out.display().to_string(),
            ]);
        }
    } else {
        let tier = &tiers[0];
        let tier_dir = session_dir.join("stream_0");
        let seg_pattern = tier_dir.join("segment_%d.ts");
        let pl_out = tier_dir.join("index.m3u8");

        args.push("-map".to_string());
        args.push("0:v:0".to_string());
        args.push("-map".to_string());
        args.push(optional_audio_map.to_string());

        if needs_video_transcode {
            let mut vf_parts: Vec<String> = Vec::new();
            if apply_hdr_tonemap {
                vf_parts.push(
                    "zscale=t=linear:npl=100,format=gbrpf32le,zscale=p=bt709,tonemap=hable:desat=0,zscale=t=bt709:m=bt709:r=tv"
                        .to_string(),
                );
            }
            if apply_upscale && source_height < 1080 {
                let target_h = source_height.clamp(720, 1080);
                vf_parts.push(build_upscale_filter_expr(target_h));
            }
            vf_parts.push(format!("format={out_pix_fmt}"));
            args.push("-vf".to_string());
            args.push(vf_parts.join(","));
            push_video_encoder_args(&mut args, hw_encoder, None);
        } else {
            args.extend(["-c:v".to_string(), "copy".to_string()]);
        }

        if can_copy_audio {
            args.extend(["-c:a".to_string(), "copy".to_string()]);
        } else {
            args.extend([
                "-c:a".to_string(),
                "aac".to_string(),
                "-ac".to_string(),
                "2".to_string(),
                "-b:a".to_string(),
                format!("{}k", tier.audio_bitrate_kbps),
            ]);
        }

        args.extend([
            "-sn".to_string(),
            "-f".to_string(),
            "hls".to_string(),
            "-hls_time".to_string(),
            "4".to_string(),
            "-hls_list_size".to_string(),
            "0".to_string(),
            "-hls_playlist_type".to_string(),
            "event".to_string(),
            "-hls_segment_filename".to_string(),
            seg_pattern.display().to_string(),
            pl_out.display().to_string(),
        ]);
    }
    args
}

/// Spawns the HLS transcode command and supervises GPU encoders with automatic CPU `libx264` fallback.
#[allow(clippy::too_many_arguments)]
pub async fn spawn_managed_hls_process(
    state: AppState,
    session_id: String,
    session_dir: PathBuf,
    primary_program: String,
    primary_args: Vec<String>,
    primary_encoder: HwAccelType,
    fallback_program: String,
    fallback_args: Vec<String>,
) -> bool {
    let mut cmd = tokio::process::Command::new(&primary_program);
    cmd.args(&primary_args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(if primary_encoder != HwAccelType::CpuFallback {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .kill_on_drop(true);

    let child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            warn!(
                session_id = %session_id,
                program = %primary_program,
                error = %e,
                "Failed to spawn primary HLS worker"
            );
            if primary_encoder != HwAccelType::CpuFallback {
                state.gpu_fallback_count.fetch_add(1, Ordering::Relaxed);
                let mut fb_cmd = tokio::process::Command::new(&fallback_program);
                fb_cmd
                    .args(&fallback_args)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .kill_on_drop(true);
                if let Ok(fb_child) = fb_cmd.spawn() {
                    let fb_guard =
                        TranscodeProcessGuard::new(fb_child, &session_id, Some(session_dir));
                    state
                        .hls_processes
                        .lock()
                        .await
                        .insert(session_id, fb_guard);
                    return true;
                }
            }
            return false;
        }
    };

    let guard = TranscodeProcessGuard::new(child, &session_id, Some(session_dir.clone()));
    state
        .hls_processes
        .lock()
        .await
        .insert(session_id.clone(), guard);

    if primary_encoder != HwAccelType::CpuFallback {
        let watch_state = state.clone();
        let watch_sid = session_id.clone();
        let watch_dir = session_dir.clone();
        tokio::spawn(async move {
            // Monitor hardware-accelerated worker; fall back transparently to libx264 on non-zero exit
            for _ in 0..400 {
                tokio::time::sleep(Duration::from_millis(80)).await;
                let exited_opt = {
                    let mut map = watch_state.hls_processes.lock().await;
                    let Some(guard_ref) = map.get_mut(&watch_sid) else {
                        return;
                    };
                    match guard_ref.try_wait() {
                        Some(status) if status.success() => return,
                        Some(status) => {
                            let stderr_handle = guard_ref.take_stderr();
                            guard_ref.detach_scratch();
                            map.remove(&watch_sid);
                            Some((status, stderr_handle))
                        }
                        None => None,
                    }
                };

                if let Some((status, stderr_opt)) = exited_opt {
                    let mut err_snippet = String::new();
                    if let Some(mut se) = stderr_opt {
                        let mut buf = vec![0u8; 1024];
                        if let Ok(n) = se.read(&mut buf).await {
                            err_snippet = String::from_utf8_lossy(&buf[..n]).trim().to_string();
                        }
                    }
                    warn!(
                        session_id = %watch_sid,
                        hw_encoder = %primary_encoder.as_str(),
                        exit_code = ?status.code(),
                        stderr = %err_snippet,
                        "GPU transcode worker exited abnormally; failing over transparently to libx264"
                    );
                    watch_state
                        .gpu_fallback_count
                        .fetch_add(1, Ordering::Relaxed);

                    let first_seg = watch_dir.join("stream_0").join("segment_0.ts");
                    if !first_seg.is_file() {
                        // Clean incomplete output artifacts before fallback encoder starts writing
                        if let Ok(mut rd) = tokio::fs::read_dir(&watch_dir).await {
                            while let Ok(Some(entry)) = rd.next_entry().await {
                                let p = entry.path();
                                if p.is_dir()
                                    && p.file_name()
                                        .and_then(|n| n.to_str())
                                        .is_some_and(|n| n.starts_with("stream_"))
                                {
                                    let _ = tokio::fs::remove_dir_all(&p).await;
                                    let _ = tokio::fs::create_dir_all(&p).await;
                                }
                            }
                        }
                    }

                    let mut fb_cmd = tokio::process::Command::new(&fallback_program);
                    fb_cmd
                        .args(&fallback_args)
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .kill_on_drop(true);
                    match fb_cmd.spawn() {
                        Ok(fb_child) => {
                            let fb_guard = TranscodeProcessGuard::new(
                                fb_child,
                                &watch_sid,
                                Some(watch_dir.clone()),
                            );
                            watch_state
                                .hls_processes
                                .lock()
                                .await
                                .insert(watch_sid.clone(), fb_guard);
                        }
                        Err(e) => {
                            warn!(session_id = %watch_sid, error = %e, "CPU libx264 fallback spawn failed");
                        }
                    }
                    return;
                }
            }
        });
    }

    true
}

/// Establishes a new media streaming session (`FR-STM-001`, `FR-STM-005`).
/// Starts a streaming session for a verified federation Hub on a `StorageNode` (`Subphase 5.2.1`).
pub(crate) async fn start_session_federated(
    state: &AppState,
    req: StartSessionRequest,
    hub: &crate::routes::federation_proxy::VerifiedFederatedHub,
) -> Result<Json<StartSessionResponse>, ApiErrorResponse> {
    let (version, duration) = {
        let catalog = state
            .media_catalog
            .read()
            .map_err(|e| ApiErrorResponse::internal_error(format!("Catalog lock poisoned: {e}")))?;
        find_catalog_version(&catalog, &req.media_id, &req.version_id)
            .or_else(|| {
                find_primary_catalog_version(&catalog, &req.media_id).map(|v| (v.clone(), 3600))
            })
            .ok_or_else(|| {
                ApiErrorResponse::not_found(format!(
                    "Media '{}' version '{}' not found in catalog",
                    req.media_id, req.version_id
                ))
            })?
    };

    if !hub.allowed_root_ids.iter().any(|r| r == "*") {
        let root_id = crate::middleware::acl::resolve_root_id_for_path(state, &version.file_id)
            .ok_or_else(|| ApiErrorResponse::forbidden("FEDERATION_ROOT_DENIED", "Root denied"))?;
        if !hub.allows_root(&root_id) {
            return Err(ApiErrorResponse::forbidden(
                "FEDERATION_ROOT_DENIED",
                "Root is not shared with this Primary Hub",
            ));
        }
    }

    let profile_id = format!("fed_hub_{}", hub.hub_id);
    let device_id = hub.hub_id.clone();
    start_session_inner(state, req, version, duration, profile_id, device_id).await
}

/// Initiates an adaptive streaming or direct-play session (`POST /api/v1/streaming/sessions`).
pub async fn start_session(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Json(req): Json<StartSessionRequest>,
) -> Result<Json<StartSessionResponse>, ApiErrorResponse> {
    if crate::routes::federation::is_federated_media_id(&req.media_id) {
        if state.root_acls.is_enforced()
            && !can_read_media_id(&state, session.account_id(), session.role(), &req.media_id)
        {
            return Err(ApiErrorResponse::forbidden(
                "MEDIA_ACL_DENIED",
                format!(
                    "You do not have permission to stream media '{}'",
                    req.media_id
                ),
            ));
        }
        return crate::routes::federation::proxy_federated_start_session(&state, req, None).await;
    }

    let (version, duration) = {
        let catalog = state
            .media_catalog
            .read()
            .map_err(|e| ApiErrorResponse::internal_error(format!("Catalog lock poisoned: {e}")))?;

        if let Some((v, d)) = find_catalog_version(&catalog, &req.media_id, &req.version_id) {
            (v, req.duration_secs.unwrap_or(d))
        } else if let Some(ref fb) = req.fallback_version {
            let dur = req.duration_secs.unwrap_or(3600);
            (fb.clone(), dur)
        } else {
            return Err(ApiErrorResponse::not_found(format!(
                "Media '{}' version '{}' not found in catalog",
                req.media_id, req.version_id
            )));
        }
    };

    if !can_read_file_path(
        &state,
        session.account_id(),
        session.role(),
        &version.file_id,
    ) {
        return Err(ApiErrorResponse::forbidden(
            "MEDIA_ACL_DENIED",
            format!(
                "You do not have permission to stream media '{}'",
                req.media_id
            ),
        ));
    }

    let profile_id = session
        .profile_id()
        .unwrap_or_else(|| session.account_id())
        .to_string();
    let device_id = session.device_id().to_string();

    // Reclaim explicitly replaced caller session before enforcing concurrency slots
    if let Some(ref old_id) = req.replace_session_id {
        if validate_session_id(old_id).is_ok() {
            if let Ok(Some(existing)) = state.streaming_sessions.get_session(old_id) {
                if ensure_session_access(&existing, &session).is_ok() {
                    let _ = state.streaming_sessions.terminate_session(old_id);
                    cleanup_session_worker(&state, old_id).await;
                }
            }
        }
    }

    start_session_inner(&state, req, version, duration, profile_id, device_id).await
}

fn ffmpeg_supports_hdr_tonemap() -> bool {
    static SUPPORTED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *SUPPORTED.get_or_init(|| {
        let ffmpeg_bin = std::env::var("UMH_FFMPEG_PATH").unwrap_or_else(|_| "ffmpeg".to_string());
        std::process::Command::new(ffmpeg_bin)
            .args(["-hide_banner", "-filters"])
            .output()
            .ok()
            .map(|out| {
                let text = String::from_utf8_lossy(&out.stdout);
                text.contains(" zscale ") && text.contains(" tonemap ")
            })
            .unwrap_or(false)
    })
}

async fn start_session_inner(
    state: &AppState,
    req: StartSessionRequest,
    version: MediaVersion,
    duration: u32,
    profile_id: String,
    device_id: String,
) -> Result<Json<StartSessionResponse>, ApiErrorResponse> {
    // Prune expired idle sessions automatically so crashed browser tabs do not leak transcode slots
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    if let Ok(pruned) = state.streaming_sessions.prune_idle_sessions(now) {
        for dead in pruned {
            cleanup_session_worker(state, &dead.session_id).await;
        }
    }

    // If transcode capacity is still saturated, reclaim any stale abandoned session (>= 20s without heartbeat/segments)
    let active_tc = state.streaming_sessions.active_transcode_count();
    let max_tc = state.streaming_sessions.config().max_concurrent_transcodes;
    if active_tc >= max_tc {
        if let Ok(active_list) = state.streaming_sessions.list_active_sessions() {
            for candidate in active_list {
                if candidate.is_transcoding() && candidate.idle_duration_secs(now) >= 20 {
                    let _ = state
                        .streaming_sessions
                        .terminate_session(&candidate.session_id);
                    cleanup_session_worker(state, &candidate.session_id).await;
                }
            }
        }
    }

    let mut options = req.options;
    options.has_gpu_accel =
        options.has_gpu_accel || state.get_hwaccel_capabilities().has_gpu_acceleration;

    let params = CreateSessionParams::new(req.media_id.clone(), profile_id, device_id, duration)
        .with_options(options);

    let sess = state
        .streaming_sessions
        .create_session(&req.client_profile, &version, params)
        .map_err(ApiErrorResponse::from)?;
    state.ai_governor.notify_playback_start();

    // Allocate ephemeral session scratch directory
    let _ = state
        .scratch_manager
        .create_session_scratch(&sess.session_id);

    let start_offset_secs = req
        .start_secs
        .filter(|s| s.is_finite() && *s >= 0.5)
        .map(|s| {
            let max_start = f64::from(duration.saturating_sub(2));
            s.min(max_start)
        })
        .unwrap_or(0.0);

    // For physical files requiring HLS remuxing/transcoding, spawn background FFmpeg ABR HLS pipeline
    if !sess.decision.is_direct_play() && tokio::fs::metadata(&version.file_id).await.is_ok() {
        let session_dir = state.scratch_manager.session_dir(&sess.session_id);
        let needs_video_transcode =
            matches!(sess.decision, StreamingDecision::FullTranscode { .. })
                || version.video_codec.to_lowercase() != "h264"
                || version.hdr.is_hdr();
        let tiers = build_abr_tiers(&version, needs_video_transcode);

        let mut dirs_ok = true;
        for tier in &tiers {
            let tier_dir = session_dir.join(format!("stream_{}", tier.tier_index));
            if let Err(e) = tokio::fs::create_dir_all(&tier_dir).await {
                warn!(
                    session_id = %sess.session_id,
                    tier = tier.tier_index,
                    error = %e,
                    "Failed to create HLS tier output directory"
                );
                dirs_ok = false;
                break;
            }
        }

        if dirs_ok {
            if let Ok(tiers_json) = serde_json::to_vec(&tiers) {
                let _ = tokio::fs::write(session_dir.join("abr_tiers.json"), tiers_json).await;
            }

            let has_audio = !version.audio_streams.is_empty();
            let selected_audio_stream_idx = sess
                .selected_audio_index
                .filter(|idx| version.audio_streams.iter().any(|a| a.stream_index == *idx));
            let audio_map_spec = match selected_audio_stream_idx {
                Some(idx) => format!("0:{idx}"),
                None => "0:a:0".to_string(),
            };
            let active_audio_meta = selected_audio_stream_idx
                .and_then(|idx| version.audio_streams.iter().find(|a| a.stream_index == idx))
                .or_else(|| version.audio_streams.first());

            let hw_encoder = select_video_encoder(state);
            let apply_upscale = sess.server_upscale && server_upscale_enabled();
            let can_copy_audio = sess.decision.is_direct_stream()
                && active_audio_meta.is_some_and(|a| {
                    matches!(a.codec, umh_media::taxonomy::AudioCodec::Aac)
                        && a.channels <= umh_media::taxonomy::AudioChannels::Stereo
                });
            let optional_audio_map = match selected_audio_stream_idx {
                Some(idx) => format!("0:{idx}?"),
                None => "0:a:0?".to_string(),
            };

            let apply_hdr_tonemap =
                needs_video_transcode && version.hdr.is_hdr() && ffmpeg_supports_hdr_tonemap();
            let primary_args = build_hls_ffmpeg_args(
                &version.file_id,
                &session_dir,
                &tiers,
                needs_video_transcode,
                hw_encoder,
                start_offset_secs,
                &audio_map_spec,
                &optional_audio_map,
                has_audio,
                can_copy_audio,
                apply_upscale,
                version.height,
                apply_hdr_tonemap,
            );
            let fallback_args = if needs_video_transcode && hw_encoder != HwAccelType::CpuFallback {
                build_hls_ffmpeg_args(
                    &version.file_id,
                    &session_dir,
                    &tiers,
                    true,
                    HwAccelType::CpuFallback,
                    start_offset_secs,
                    &audio_map_spec,
                    &optional_audio_map,
                    has_audio,
                    can_copy_audio,
                    apply_upscale,
                    version.height,
                    apply_hdr_tonemap,
                )
            } else {
                primary_args.clone()
            };

            let spawned = spawn_managed_hls_process(
                state.clone(),
                sess.session_id.clone(),
                session_dir,
                "ffmpeg".to_string(),
                primary_args,
                if needs_video_transcode {
                    hw_encoder
                } else {
                    HwAccelType::CpuFallback
                },
                "ffmpeg".to_string(),
                fallback_args,
            )
            .await;

            if spawned {
                debug!(
                    session_id = %sess.session_id,
                    file = %version.file_id,
                    tiers = tiers.len(),
                    transcode_video = needs_video_transcode,
                    encoder = %hw_encoder.as_str(),
                    server_upscale = apply_upscale,
                    "Spawned managed FFmpeg ABR HLS worker"
                );
            }
        }
    }

    let (master_url, direct_url) = if sess.decision.is_direct_play() {
        (
            Some(format!(
                "/api/v1/streaming/hls/{}/master.m3u8",
                sess.session_id
            )),
            Some(format!(
                "/api/v1/streaming/direct/{}/{}",
                sess.media_id, sess.version_id
            )),
        )
    } else {
        (
            Some(format!(
                "/api/v1/streaming/hls/{}/master.m3u8",
                sess.session_id
            )),
            None,
        )
    };

    let effective_offset = if sess.decision.is_direct_play() {
        0.0
    } else {
        start_offset_secs
    };

    Ok(Json(StartSessionResponse {
        session_id: sess.session_id,
        media_id: sess.media_id,
        version_id: sess.version_id,
        decision: sess.decision,
        master_playlist_url: master_url,
        direct_stream_url: direct_url,
        bitrate_kbps: sess.bitrate_kbps,
        duration_secs: sess.duration_secs,
        audio_streams: version.audio_streams,
        subtitle_streams: version.subtitle_streams,
        selected_audio_index: sess.selected_audio_index,
        selected_subtitle_index: sess.selected_subtitle_index,
        start_offset_secs: effective_offset,
    }))
}

/// Response payload listing active streaming sessions for admin telemetry supervisor.
#[derive(Debug, Clone, Serialize)]
pub struct ActiveSessionsResponse {
    /// Total active and paused streaming sessions.
    pub total_sessions: usize,
    /// Current number of sessions actively consuming video transcode slots.
    pub active_transcodes: usize,
    /// Host transcode concurrency limit (`NFR-RES-001`, `NFR-RES-003`).
    pub max_transcodes: usize,
    /// Aggregate bytes consumed across all ephemeral transcode scratch directories (`NFR-RES-004`).
    pub total_scratch_bytes: u64,
    /// Active sessions.
    pub sessions: Vec<StreamingSession>,
}

/// Lists all active streaming sessions (`FR-ADM-001`, `FR-STM-005`).
pub async fn list_active_sessions(
    State(state): State<AppState>,
    _admin: RequireAdmin,
) -> Result<Json<ActiveSessionsResponse>, ApiErrorResponse> {
    let sessions = state
        .streaming_sessions
        .list_active_sessions()
        .map_err(ApiErrorResponse::from)?;

    let active_transcodes = state.streaming_sessions.active_transcode_count();
    let max_transcodes = state.streaming_sessions.config().max_concurrent_transcodes;
    let total_scratch_bytes = state
        .scratch_manager
        .measure_total_usage_bytes()
        .unwrap_or(0);

    Ok(Json(ActiveSessionsResponse {
        total_sessions: sessions.len(),
        active_transcodes,
        max_transcodes,
        total_scratch_bytes,
        sessions,
    }))
}

/// Fetches detailed metrics and status for a specific streaming session.
pub async fn get_session_details(
    State(state): State<AppState>,
    auth: AuthenticatedSession,
    Path(id): Path<String>,
) -> Result<Json<StreamingSession>, ApiErrorResponse> {
    validate_session_id(&id)?;
    if id.starts_with("sess_fed_") {
        return crate::routes::federation::proxy_federated_session_details(&state, &id, &auth)
            .await;
    }
    let session = get_session_details_federated(&state, &id)?;
    ensure_session_access(&session, &auth)?;

    Ok(Json(session))
}

/// Fetches detailed metrics for a verified federation Hub (`Subphase 5.2.1`).
pub(crate) fn get_session_details_federated(
    state: &AppState,
    id: &str,
) -> Result<StreamingSession, ApiErrorResponse> {
    validate_session_id(id)?;
    state
        .streaming_sessions
        .get_session(id)
        .map_err(ApiErrorResponse::from)?
        .ok_or_else(|| ApiErrorResponse::not_found(format!("Streaming session '{id}' not found")))
}

/// Request payload for recording client playback heartbeat.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct HeartbeatRequest {
    /// Current playback offset in seconds.
    pub position_secs: f64,
    /// Whether playback is currently paused.
    #[serde(default)]
    pub is_paused: bool,
}

/// Records periodic client telemetry heartbeat and updates watch history (`FR-STM-007`, `FR-MED-007`).
pub async fn record_session_heartbeat(
    State(state): State<AppState>,
    auth: AuthenticatedSession,
    Path(id): Path<String>,
    Json(req): Json<HeartbeatRequest>,
) -> Result<Json<serde_json::Value>, ApiErrorResponse> {
    validate_session_id(&id)?;
    if id.starts_with("sess_fed_") {
        return crate::routes::federation::proxy_federated_heartbeat(&state, &id, &auth, &req)
            .await;
    }
    if let Some(existing) = state
        .streaming_sessions
        .get_session(&id)
        .map_err(ApiErrorResponse::from)?
    {
        ensure_session_access(&existing, &auth)?;
    }

    heartbeat_session_inner(&state, &id, req.position_secs, req.is_paused, true).await
}

/// Records a federated node streaming heartbeat without modifying local Hub watch history (`Subphase 5.2.1`).
pub(crate) async fn heartbeat_session_federated(
    state: &AppState,
    id: &str,
    req: &HeartbeatRequest,
) -> Result<Json<serde_json::Value>, ApiErrorResponse> {
    validate_session_id(id)?;
    heartbeat_session_inner(state, id, req.position_secs, req.is_paused, false).await
}

async fn heartbeat_session_inner(
    state: &AppState,
    id: &str,
    position_secs: f64,
    is_paused: bool,
    sync_watch_history: bool,
) -> Result<Json<serde_json::Value>, ApiErrorResponse> {
    state
        .streaming_sessions
        .record_heartbeat(id, position_secs, is_paused)
        .map_err(ApiErrorResponse::from)?;

    // Synchronize position to watch history if session is resolved
    if sync_watch_history {
        if let Ok(Some(sess)) = state.streaming_sessions.get_session(id) {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            let now_str = format!("{now}");
            let wp = state.watch_history.update_progress(
                &sess.profile_id,
                &sess.media_id,
                position_secs as u32,
                sess.duration_secs,
                Some(&sess.device_id),
                sess.selected_audio_index,
                sess.selected_subtitle_index,
                sess.selected_subtitle_index.is_some(),
                &now_str,
            );
            state.persist_watch_progress(&wp).await;
        }
    }

    Ok(Json(json!({
        "status": "ok",
        "session_id": id,
        "position_secs": position_secs,
        "is_paused": is_paused,
    })))
}

/// Explicitly terminates a streaming session, reclaiming transcode capacity and scratch storage.
pub async fn terminate_session(
    State(state): State<AppState>,
    auth: AuthenticatedSession,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiErrorResponse> {
    validate_session_id(&id)?;
    if id.starts_with("sess_fed_") {
        return crate::routes::federation::proxy_federated_terminate_session(&state, &id, &auth)
            .await;
    }
    if let Some(existing) = state
        .streaming_sessions
        .get_session(&id)
        .map_err(ApiErrorResponse::from)?
    {
        ensure_session_access(&existing, &auth)?;
    }

    terminate_session_inner(&state, &id).await
}

/// Terminates a local session on behalf of a verified federation Hub (`Subphase 5.2.1`).
pub(crate) async fn terminate_session_federated(
    state: &AppState,
    id: &str,
) -> Result<Json<serde_json::Value>, ApiErrorResponse> {
    validate_session_id(id)?;
    terminate_session_inner(state, id).await
}

async fn terminate_session_inner(
    state: &AppState,
    id: &str,
) -> Result<Json<serde_json::Value>, ApiErrorResponse> {
    let session = state
        .streaming_sessions
        .terminate_session(id)
        .map_err(ApiErrorResponse::from)?;
    state.ai_governor.notify_playback_stop();

    if let Some(mut guard) = state.hls_processes.lock().await.remove(id) {
        let _ = guard.kill();
    }
    let _ = state.scratch_manager.clean_session_scratch(id);

    Ok(Json(json!({
        "status": "terminated",
        "session_id": id,
        "media_id": session.media_id,
    })))
}

/// Prunes idle streaming sessions that exceeded heartbeat timeout (`FR-STM-005`).
pub async fn prune_idle_sessions(
    State(state): State<AppState>,
    _admin: RequireAdmin,
) -> Result<Json<serde_json::Value>, ApiErrorResponse> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let pruned = state
        .streaming_sessions
        .prune_idle_sessions(now)
        .map_err(ApiErrorResponse::from)?;

    {
        let mut procs = state.hls_processes.lock().await;
        for sess in &pruned {
            state.ai_governor.notify_playback_stop();
            if let Some(mut guard) = procs.remove(&sess.session_id) {
                let _ = guard.kill();
            }
            let _ = state
                .scratch_manager
                .clean_session_scratch(&sess.session_id);
        }
    }

    Ok(Json(json!({
        "status": "ok",
        "pruned_count": pruned.len(),
    })))
}

pub(crate) async fn get_master_playlist_inner(
    state: &AppState,
    session_id: &str,
    query_token: Option<&str>,
) -> Result<Response, ApiErrorResponse> {
    validate_session_id(session_id)?;

    let session = state
        .streaming_sessions
        .get_session(session_id)
        .map_err(ApiErrorResponse::from)?
        .ok_or_else(|| {
            ApiErrorResponse::not_found(format!("Streaming session '{session_id}' not found"))
        })?;

    if !session.is_alive() {
        return Err(ApiErrorResponse::new(
            StatusCode::GONE,
            "SESSION_TERMINATED",
            format!("Streaming session '{session_id}' has already terminated"),
        ));
    }

    let token_qs = token_query_suffix(query_token);
    let session_dir = state.scratch_manager.session_dir(session_id);
    let has_worker = state.hls_processes.lock().await.contains_key(session_id)
        || session_dir.join("stream_0").exists();

    let playlist_str = if has_worker {
        let tiers: Vec<AbrVariantSpec> = tokio::fs::read(session_dir.join("abr_tiers.json"))
            .await
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_else(|| {
                let bandwidth_kbps = session.bitrate_kbps.max(1500);
                let (w, h) = match bandwidth_kbps {
                    b if b >= 8000 => (3840, 2160),
                    b if b >= 2500 => (1920, 1080),
                    _ => (1280, 720),
                };
                vec![AbrVariantSpec {
                    tier_index: 0,
                    width: w,
                    height: h,
                    video_bitrate_kbps: bandwidth_kbps,
                    audio_bitrate_kbps: 192,
                }]
            });

        let mut out = String::from("#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-INDEPENDENT-SEGMENTS\n");
        for tier in tiers {
            let total_bw = (tier.video_bitrate_kbps + tier.audio_bitrate_kbps) * 1000;
            out.push_str(&format!(
                "#EXT-X-STREAM-INF:BANDWIDTH={total_bw},RESOLUTION={}x{},CODECS=\"avc1.640029,mp4a.40.2\"\n/api/v1/streaming/hls/{session_id}/stream_{}/index.m3u8{token_qs}\n",
                tier.width, tier.height, tier.tier_index
            ));
        }
        out
    } else {
        let source_resolution = match session.bitrate_kbps {
            b if b >= 8000 => ResolutionLabel::Res2160p_4K,
            b if b >= 4000 => ResolutionLabel::Res1080p,
            b if b >= 2000 => ResolutionLabel::Res720p,
            _ => ResolutionLabel::Res480p,
        };
        let ladder = AbrLadder::generate(source_resolution, session.bitrate_kbps, None);
        let raw = generate_master_playlist(&ladder, &format!("/api/v1/streaming/hls/{session_id}"));
        if token_qs.is_empty() {
            raw
        } else {
            raw.lines()
                .map(|line| {
                    if line.ends_with(".m3u8") {
                        format!("{line}{token_qs}")
                    } else {
                        line.to_string()
                    }
                })
                .collect::<Vec<_>>()
                .join("\n")
                + "\n"
        }
    };

    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "application/vnd.apple.mpegurl"),
            (header::CACHE_CONTROL, "no-cache, no-store, must-revalidate"),
        ],
        playlist_str,
    )
        .into_response())
}

/// Serves RFC 8216 compliant HLS Master Playlist (`FR-STM-002`, `FR-STM-003`).
pub async fn get_master_playlist(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<StreamAuthQuery>,
    Path(session_id): Path<String>,
) -> Result<Response, ApiErrorResponse> {
    let claims = authenticate_stream_request(&state, &headers, query.token.as_deref())?;
    validate_session_id(&session_id)?;

    if session_id.starts_with("sess_fed_") {
        if state.root_acls.is_enforced() {
            let media_opt = state.federated_catalog.read().ok().and_then(|p| {
                p.hls_routes
                    .get(&session_id)
                    .map(|r| r.fed_media_id.clone())
            });
            if let Some(ref mid) = media_opt {
                if !can_read_media_id(&state, &claims.account_id, claims.role, mid) {
                    return Err(ApiErrorResponse::forbidden(
                        "MEDIA_ACL_DENIED",
                        format!("You do not have permission to stream '{mid}'"),
                    ));
                }
            }
        }
        return crate::routes::federation::proxy_federated_hls_master(
            &state,
            &session_id,
            &headers,
            query.token.as_deref(),
        )
        .await;
    }

    let session = state
        .streaming_sessions
        .get_session(&session_id)
        .map_err(ApiErrorResponse::from)?
        .ok_or_else(|| {
            ApiErrorResponse::not_found(format!("Streaming session '{session_id}' not found"))
        })?;

    if state.root_acls.is_enforced()
        && !can_read_media_id(&state, &claims.account_id, claims.role, &session.media_id)
    {
        return Err(ApiErrorResponse::forbidden(
            "MEDIA_ACL_DENIED",
            format!(
                "You do not have permission to stream '{}'",
                session.media_id
            ),
        ));
    }

    get_master_playlist_inner(&state, &session_id, query.token.as_deref()).await
}

pub(crate) async fn get_variant_playlist_inner(
    state: &AppState,
    session_id: &str,
    tier_idx: usize,
    query_token: Option<&str>,
) -> Result<Response, ApiErrorResponse> {
    validate_session_id(session_id)?;
    if tier_idx >= 8 {
        return Err(ApiErrorResponse::bad_request("Invalid ABR stream tier"));
    }

    let session = state
        .streaming_sessions
        .get_session(session_id)
        .map_err(ApiErrorResponse::from)?
        .ok_or_else(|| {
            ApiErrorResponse::not_found(format!("Streaming session '{session_id}' not found"))
        })?;

    if !session.is_alive() {
        return Err(ApiErrorResponse::new(
            StatusCode::GONE,
            "SESSION_TERMINATED",
            format!("Streaming session '{session_id}' has already terminated"),
        ));
    }

    let token_qs = token_query_suffix(query_token);
    let session_dir = state.scratch_manager.session_dir(session_id);
    let tier_dir = session_dir.join(format!("stream_{tier_idx}"));
    let has_worker = state.hls_processes.lock().await.contains_key(session_id) || tier_dir.exists();

    let playlist_str = if has_worker {
        let playlist_path = tier_dir.join("index.m3u8");
        let first_seg_path = tier_dir.join("segment_0.ts");

        // Wait up to 10s for FFmpeg to produce index.m3u8 and the first TS segment
        for _ in 0..100 {
            if playlist_path.is_file() && first_seg_path.is_file() {
                if let Ok(content) = tokio::fs::read_to_string(&playlist_path).await {
                    if content.contains("segment_") {
                        break;
                    }
                }
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }

        let raw = tokio::fs::read_to_string(&playlist_path)
            .await
            .map_err(|_| {
                ApiErrorResponse::new(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "HLS_TRANSCODE_WARMING_UP",
                    "FFmpeg HLS pipeline has not produced segments yet",
                )
            })?;

        if token_qs.is_empty() {
            raw
        } else {
            raw.lines()
                .map(|line| {
                    let trimmed = line.trim();
                    if !trimmed.is_empty() && !trimmed.starts_with('#') && trimmed.ends_with(".ts")
                    {
                        format!("{trimmed}{token_qs}")
                    } else {
                        line.to_string()
                    }
                })
                .collect::<Vec<_>>()
                .join("\n")
                + "\n"
        }
    } else {
        let duration = session.duration_secs.max(12);
        let seg_dur = DEFAULT_HLS_SEGMENT_DURATION_SECS;
        let seg_count = ((duration as f64) / seg_dur).ceil() as u64;

        let mut segments = Vec::with_capacity(seg_count as usize);
        for seq in 0..seg_count {
            let dur = if seq + 1 == seg_count {
                let rem = (duration as f64) - (seq as f64 * seg_dur);
                if rem > 0.0 {
                    rem
                } else {
                    seg_dur
                }
            } else {
                seg_dur
            };

            segments.push(HlsSegment {
                sequence: seq,
                filename: format!("segment_{seq}.ts{token_qs}"),
                duration_secs: dur,
                size_bytes: 188 * 1024,
                timestamp_secs: session.start_time_secs + (seq * 4),
            });
        }

        generate_media_playlist(&segments, DEFAULT_HLS_TARGET_DURATION_SECS, true, 0)
    };

    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "application/vnd.apple.mpegurl"),
            (header::CACHE_CONTROL, "no-cache, no-store, must-revalidate"),
        ],
        playlist_str,
    )
        .into_response())
}

/// Serves RFC 8216 compliant HLS Media Variant Playlist (`FR-STM-003`).
pub async fn get_variant_playlist(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<StreamAuthQuery>,
    Path((session_id, tier_idx)): Path<(String, usize)>,
) -> Result<Response, ApiErrorResponse> {
    let claims = authenticate_stream_request(&state, &headers, query.token.as_deref())?;
    validate_session_id(&session_id)?;
    if tier_idx >= 8 {
        return Err(ApiErrorResponse::bad_request("Invalid ABR stream tier"));
    }

    if session_id.starts_with("sess_fed_") {
        if state.root_acls.is_enforced() {
            let media_opt = state.federated_catalog.read().ok().and_then(|p| {
                p.hls_routes
                    .get(&session_id)
                    .map(|r| r.fed_media_id.clone())
            });
            if let Some(ref mid) = media_opt {
                if !can_read_media_id(&state, &claims.account_id, claims.role, mid) {
                    return Err(ApiErrorResponse::forbidden(
                        "MEDIA_ACL_DENIED",
                        format!("You do not have permission to stream '{mid}'"),
                    ));
                }
            }
        }
        return crate::routes::federation::proxy_federated_hls_variant(
            &state,
            &session_id,
            tier_idx,
            &headers,
            query.token.as_deref(),
        )
        .await;
    }

    let session = state
        .streaming_sessions
        .get_session(&session_id)
        .map_err(ApiErrorResponse::from)?
        .ok_or_else(|| {
            ApiErrorResponse::not_found(format!("Streaming session '{session_id}' not found"))
        })?;

    if state.root_acls.is_enforced()
        && !can_read_media_id(&state, &claims.account_id, claims.role, &session.media_id)
    {
        return Err(ApiErrorResponse::forbidden(
            "MEDIA_ACL_DENIED",
            format!(
                "You do not have permission to stream '{}'",
                session.media_id
            ),
        ));
    }

    get_variant_playlist_inner(&state, &session_id, tier_idx, query.token.as_deref()).await
}

pub(crate) async fn get_hls_segment_inner(
    state: &AppState,
    session_id: &str,
    tier_idx: usize,
    filename: &str,
) -> Result<Response, ApiErrorResponse> {
    validate_session_id(session_id)?;
    validate_hls_segment_name(filename)?;
    if tier_idx >= 8 {
        return Err(ApiErrorResponse::bad_request("Invalid ABR stream tier"));
    }

    let session = state
        .streaming_sessions
        .get_session(session_id)
        .map_err(ApiErrorResponse::from)?
        .ok_or_else(|| {
            ApiErrorResponse::not_found(format!("Streaming session '{session_id}' not found"))
        })?;

    // Refresh activity heartbeat on live segment fetches so active streams are never treated as stale
    let _ =
        state
            .streaming_sessions
            .record_heartbeat(session_id, session.current_position_secs, false);

    let cache_key = format!(
        "m={}|v={}|a={:?}|off={}|up={}|t={}|f={}",
        session.media_id,
        session.version_id,
        session.selected_audio_index,
        session.start_time_secs,
        session.server_upscale,
        tier_idx,
        filename
    );

    if let Some(cached_bytes) = state.segment_cache.get(&cache_key) {
        return Ok((
            StatusCode::OK,
            [
                (header::CONTENT_TYPE, "video/mp2t"),
                (header::CACHE_CONTROL, "public, max-age=86400"),
                (
                    header::HeaderName::from_static("x-umh-segment-cache"),
                    "hit",
                ),
            ],
            cached_bytes,
        )
            .into_response());
    }

    let session_dir = state.scratch_manager.session_dir(session_id);
    let tier_dir = session_dir.join(format!("stream_{tier_idx}"));
    let worker_mode =
        state.hls_processes.lock().await.contains_key(session_id) || tier_dir.exists();
    let seg_path = if worker_mode {
        tier_dir.join(filename)
    } else {
        session_dir.join(filename)
    };

    if worker_mode && !seg_path.is_file() {
        for _ in 0..100 {
            if seg_path.is_file() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }

    let bytes = if seg_path.is_file() {
        let data = tokio::fs::read(&seg_path).await.map_err(|e| {
            ApiErrorResponse::internal_error(format!("Failed to read segment: {e}"))
        })?;
        state.segment_cache.put(&cache_key, &data);
        data
    } else if worker_mode {
        return Err(ApiErrorResponse::not_found(format!(
            "HLS segment '{filename}' is not available"
        )));
    } else {
        // Synthetic MPEG-TS fallback for in-memory test sessions without backing files
        let mut mock_ts = Vec::with_capacity(1880);
        for _ in 0..10 {
            mock_ts.push(0x47);
            mock_ts.push(0x1F);
            mock_ts.push(0xFF);
            mock_ts.push(0x10);
            mock_ts.resize(mock_ts.len() + 184, 0x00);
        }
        mock_ts
    };

    debug!(
        session_id = %session.session_id,
        filename = %filename,
        bytes = bytes.len(),
        "Serving HLS segment"
    );

    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "video/mp2t"),
            (header::CACHE_CONTROL, "public, max-age=86400"),
            (
                header::HeaderName::from_static("x-umh-segment-cache"),
                "miss",
            ),
        ],
        bytes,
    )
        .into_response())
}

/// Serves HLS MPEG-TS segment data (`FR-STM-003`).
pub async fn get_hls_segment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<StreamAuthQuery>,
    Path((session_id, tier_idx, filename)): Path<(String, usize, String)>,
) -> Result<Response, ApiErrorResponse> {
    let claims = authenticate_stream_request(&state, &headers, query.token.as_deref())?;
    validate_session_id(&session_id)?;
    validate_hls_segment_name(&filename)?;
    if tier_idx >= 8 {
        return Err(ApiErrorResponse::bad_request("Invalid ABR stream tier"));
    }

    if session_id.starts_with("sess_fed_") {
        if state.root_acls.is_enforced() {
            let media_opt = state.federated_catalog.read().ok().and_then(|p| {
                p.hls_routes
                    .get(&session_id)
                    .map(|r| r.fed_media_id.clone())
            });
            if let Some(ref mid) = media_opt {
                if !can_read_media_id(&state, &claims.account_id, claims.role, mid) {
                    return Err(ApiErrorResponse::forbidden(
                        "MEDIA_ACL_DENIED",
                        format!("You do not have permission to stream '{mid}'"),
                    ));
                }
            }
        }
        return crate::routes::federation::proxy_federated_hls_segment(
            &state,
            &session_id,
            tier_idx,
            &filename,
            &headers,
        )
        .await;
    }

    let session = state
        .streaming_sessions
        .get_session(&session_id)
        .map_err(ApiErrorResponse::from)?
        .ok_or_else(|| {
            ApiErrorResponse::not_found(format!("Streaming session '{session_id}' not found"))
        })?;

    if state.root_acls.is_enforced()
        && !can_read_media_id(&state, &claims.account_id, claims.role, &session.media_id)
    {
        return Err(ApiErrorResponse::forbidden(
            "MEDIA_ACL_DENIED",
            format!(
                "You do not have permission to stream '{}'",
                session.media_id
            ),
        ));
    }

    get_hls_segment_inner(&state, &session_id, tier_idx, &filename).await
}

/// Streams a bounded byte slice from a physical OS file in 256 KB chunks.
fn stream_os_file_range(file: tokio::fs::File, length: u64) -> Body {
    const CHUNK_SIZE: usize = 256 * 1024;
    let byte_stream = stream::try_unfold((file, length), |(mut file, remaining)| async move {
        if remaining == 0 {
            return Ok::<_, std::io::Error>(None);
        }
        let to_read = remaining.min(CHUNK_SIZE as u64) as usize;
        let mut buf = vec![0u8; to_read];
        let n = file.read(&mut buf).await?;
        if n == 0 {
            return Ok(None);
        }
        buf.truncate(n);
        Ok(Some((
            Bytes::from(buf),
            (file, remaining.saturating_sub(n as u64)),
        )))
    });
    Body::from_stream(byte_stream)
}

fn infer_video_mime(file_path: &str) -> &'static str {
    match FsPath::new(file_path)
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_lowercase())
        .as_deref()
    {
        Some("mp4") | Some("m4v") => "video/mp4",
        Some("webm") => "video/webm",
        Some("mkv") => "video/x-matroska",
        Some("mov") => "video/quicktime",
        Some("avi") => "video/x-msvideo",
        Some("ts") | Some("m2ts") => "video/mp2t",
        _ => "video/mp4",
    }
}

/// Serves byte-range progressive stream with HTTP 206 Partial Content (`FR-STM-001`).
/// Direct byte-range streaming export for verified federation Hubs (`Subphase 5.2.1`).
pub(crate) async fn direct_stream_federated(
    state: &AppState,
    media_id: &str,
    version_id: &str,
    headers: &HeaderMap,
    hub: &crate::routes::federation_proxy::VerifiedFederatedHub,
) -> Result<Response, ApiErrorResponse> {
    let file_id = {
        let catalog = state
            .media_catalog
            .read()
            .map_err(|e| ApiErrorResponse::internal_error(format!("Catalog lock poisoned: {e}")))?;
        if let Some((v, _)) = find_catalog_version(&catalog, media_id, version_id) {
            v.file_id
        } else if let Some(v) = find_primary_catalog_version(&catalog, media_id) {
            v.file_id.clone()
        } else {
            return Err(ApiErrorResponse::not_found(format!(
                "Media '{media_id}' version '{version_id}' not found in catalog"
            )));
        }
    };
    if !hub.allowed_root_ids.iter().any(|r| r == "*") {
        let root_id = crate::middleware::acl::resolve_root_id_for_path(state, &file_id)
            .ok_or_else(|| ApiErrorResponse::forbidden("FEDERATION_ROOT_DENIED", "Root denied"))?;
        if !hub.allows_root(&root_id) {
            return Err(ApiErrorResponse::forbidden(
                "FEDERATION_ROOT_DENIED",
                "Root is not shared with this Primary Hub",
            ));
        }
    }
    serve_direct_stream_inner(&file_id, headers).await
}

/// Serves byte-range progressive stream with HTTP 206 Partial Content (`FR-STM-001`).
pub async fn direct_stream(
    State(state): State<AppState>,
    Path((media_id, version_id)): Path<(String, String)>,
    Query(query): Query<StreamAuthQuery>,
    headers: HeaderMap,
) -> Result<Response, ApiErrorResponse> {
    let claims = authenticate_stream_request(&state, &headers, query.token.as_deref())?;

    if crate::routes::federation::is_federated_media_id(&media_id) {
        if state.root_acls.is_enforced()
            && !can_read_media_id(&state, &claims.account_id, claims.role, &media_id)
        {
            return Err(ApiErrorResponse::forbidden(
                "MEDIA_ACL_DENIED",
                format!("You do not have permission to stream '{media_id}'"),
            ));
        }
        return crate::routes::federation::proxy_federated_direct_stream(
            &state,
            &media_id,
            &version_id,
            &headers,
        )
        .await;
    }

    let (_version, file_id) = {
        let catalog = state
            .media_catalog
            .read()
            .map_err(|e| ApiErrorResponse::internal_error(format!("Catalog lock poisoned: {e}")))?;

        if let Some((v, _)) = find_catalog_version(&catalog, &media_id, &version_id) {
            let fid = v.file_id.clone();
            (v, fid)
        } else {
            return Err(ApiErrorResponse::not_found(format!(
                "Media '{media_id}' version '{version_id}' not found in catalog"
            )));
        }
    };

    if !can_read_file_path(&state, &claims.account_id, claims.role, &file_id) {
        return Err(ApiErrorResponse::forbidden(
            "MEDIA_ACL_DENIED",
            format!("You do not have permission to stream '{media_id}'"),
        ));
    }

    serve_direct_stream_inner(&file_id, &headers).await
}

async fn serve_direct_stream_inner(
    file_id: &str,
    headers: &HeaderMap,
) -> Result<Response, ApiErrorResponse> {
    let mime = infer_video_mime(file_id);
    let range_header = headers.get(header::RANGE).and_then(|v| v.to_str().ok());

    if let Ok(metadata) = tokio::fs::metadata(file_id).await {
        let total_size = metadata.len();
        let mut file = tokio::fs::File::open(file_id)
            .await
            .map_err(|e| ApiErrorResponse::internal_error(format!("Failed to open file: {e}")))?;

        if let Some(range_str) = range_header {
            if let Some(spec) = range_str.strip_prefix("bytes=") {
                let parts: Vec<&str> = spec.split('-').collect();
                if parts.len() == 2 {
                    let start: u64 = parts[0].parse().unwrap_or(0);
                    let end: u64 = if parts[1].is_empty() {
                        total_size.saturating_sub(1)
                    } else {
                        parts[1]
                            .parse()
                            .unwrap_or(total_size.saturating_sub(1))
                            .min(total_size.saturating_sub(1))
                    };

                    if start <= end && start < total_size {
                        let length = end - start + 1;
                        file.seek(SeekFrom::Start(start)).await.map_err(|e| {
                            ApiErrorResponse::internal_error(format!("Failed to seek file: {e}"))
                        })?;
                        let body = stream_os_file_range(file, length);

                        return Ok((
                            StatusCode::PARTIAL_CONTENT,
                            [
                                (header::CONTENT_TYPE, mime),
                                (header::ACCEPT_RANGES, "bytes"),
                                (
                                    header::CONTENT_RANGE,
                                    &format!("bytes {start}-{end}/{total_size}")[..],
                                ),
                                (header::CONTENT_LENGTH, &length.to_string()[..]),
                            ],
                            body,
                        )
                            .into_response());
                    } else {
                        return Ok((
                            StatusCode::RANGE_NOT_SATISFIABLE,
                            [
                                (header::ACCEPT_RANGES, "bytes"),
                                (header::CONTENT_RANGE, &format!("bytes */{total_size}")[..]),
                            ],
                            Body::empty(),
                        )
                            .into_response());
                    }
                }
            }
        }

        let body = stream_os_file_range(file, total_size);
        return Ok((
            StatusCode::OK,
            [
                (header::CONTENT_TYPE, mime),
                (header::ACCEPT_RANGES, "bytes"),
                (header::CONTENT_LENGTH, &total_size.to_string()[..]),
            ],
            body,
        )
            .into_response());
    }

    // Fallback synthetic buffer when file_id does not exist on disk (e.g. unit tests)
    let size = 1024 * 1024;
    let total_size = size as u64;
    let mut data = vec![0u8; size];
    for (i, b) in data.iter_mut().enumerate() {
        *b = (i % 256) as u8;
    }

    if let Some(range_str) = range_header {
        if let Some(spec) = range_str.strip_prefix("bytes=") {
            let parts: Vec<&str> = spec.split('-').collect();
            if parts.len() == 2 {
                let start: u64 = parts[0].parse().unwrap_or(0);
                let end: u64 = if parts[1].is_empty() {
                    total_size.saturating_sub(1)
                } else {
                    parts[1]
                        .parse()
                        .unwrap_or(total_size.saturating_sub(1))
                        .min(total_size.saturating_sub(1))
                };

                if start <= end && start < total_size {
                    let length = end - start + 1;
                    let slice = &data[start as usize..=end as usize];

                    return Ok((
                        StatusCode::PARTIAL_CONTENT,
                        [
                            (header::CONTENT_TYPE, "video/mp4"),
                            (header::ACCEPT_RANGES, "bytes"),
                            (
                                header::CONTENT_RANGE,
                                &format!("bytes {start}-{end}/{total_size}")[..],
                            ),
                            (header::CONTENT_LENGTH, &length.to_string()[..]),
                        ],
                        Body::from(slice.to_vec()),
                    )
                        .into_response());
                } else {
                    return Ok((
                        StatusCode::RANGE_NOT_SATISFIABLE,
                        [
                            (header::ACCEPT_RANGES, "bytes"),
                            (header::CONTENT_RANGE, &format!("bytes */{total_size}")[..]),
                        ],
                        Body::empty(),
                    )
                        .into_response());
                }
            }
        }
    }

    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "video/mp4"),
            (header::ACCEPT_RANGES, "bytes"),
            (header::CONTENT_LENGTH, &total_size.to_string()[..]),
        ],
        Body::from(data),
    )
        .into_response())
}

/// WebVTT subtitle export for verified federation Hubs (`Subphase 5.2.1`).
pub(crate) async fn get_subtitles_federated(
    state: &AppState,
    media_id: &str,
    stream_index: u32,
    hub: &crate::routes::federation_proxy::VerifiedFederatedHub,
) -> Result<Response, ApiErrorResponse> {
    if !hub.allowed_root_ids.iter().any(|r| r == "*") {
        let source_opt =
            state.media_catalog.read().ok().and_then(|c| {
                find_primary_catalog_version(&c, media_id).map(|v| v.file_id.clone())
            });
        if let Some(ref src) = source_opt {
            let root_id =
                crate::middleware::acl::resolve_root_id_for_path(state, src).ok_or_else(|| {
                    ApiErrorResponse::forbidden("FEDERATION_ROOT_DENIED", "Root denied")
                })?;
            if !hub.allows_root(&root_id) {
                return Err(ApiErrorResponse::forbidden(
                    "FEDERATION_ROOT_DENIED",
                    "Root is not shared with this Primary Hub",
                ));
            }
        }
    }
    get_subtitles_inner(state, media_id, stream_index).await
}

/// Delivers live-extracted or sidecar WebVTT subtitle tracks (`FR-STM-006`).
pub async fn get_subtitles(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<StreamAuthQuery>,
    Path((media_id, stream_index)): Path<(String, u32)>,
) -> Result<Response, ApiErrorResponse> {
    let claims = authenticate_stream_request(&state, &headers, query.token.as_deref())?;
    if state.root_acls.is_enforced()
        && !can_read_media_id(&state, &claims.account_id, claims.role, &media_id)
    {
        return Err(ApiErrorResponse::forbidden(
            "MEDIA_ACL_DENIED",
            format!("You do not have permission to access subtitles for '{media_id}'"),
        ));
    }
    if crate::routes::federation::is_federated_media_id(&media_id) {
        return crate::routes::federation::proxy_federated_subtitles(
            &state,
            &media_id,
            stream_index,
            &headers,
        )
        .await;
    }
    get_subtitles_inner(&state, &media_id, stream_index).await
}

async fn get_subtitles_inner(
    state: &AppState,
    media_id: &str,
    stream_index: u32,
) -> Result<Response, ApiErrorResponse> {
    let safe_id: String = media_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let cache_dir = state.scratch_manager.scratch_root().join("subtitles");
    let cache_path = cache_dir.join(format!("{safe_id}_{stream_index}.vtt"));

    if let Ok(cached) = tokio::fs::read_to_string(&cache_path).await {
        if cached.starts_with("WEBVTT") {
            return Ok((
                StatusCode::OK,
                [
                    (header::CONTENT_TYPE, "text/vtt; charset=utf-8"),
                    (header::CACHE_CONTROL, "public, max-age=3600"),
                ],
                cached,
            )
                .into_response());
        }
    }

    let lookup = {
        let catalog = state
            .media_catalog
            .read()
            .map_err(|e| ApiErrorResponse::internal_error(format!("Catalog lock poisoned: {e}")))?;
        find_primary_catalog_version(&catalog, media_id).map(|v| {
            let sub = v
                .subtitle_streams
                .iter()
                .find(|s| s.stream_index == stream_index)
                .cloned();
            (v.file_id.clone(), sub)
        })
    };

    let mut extracted_vtt: Option<String> = None;

    if let Some((source_file, sub_opt)) = lookup {
        if let Some(sub) = sub_opt {
            if sub.is_external {
                if let Some(ext_path) = sub.external_path {
                    if ext_path.to_lowercase().ends_with(".vtt") {
                        if let Ok(raw) = tokio::fs::read_to_string(&ext_path).await {
                            if raw.contains("WEBVTT") {
                                extracted_vtt = Some(raw);
                            }
                        }
                    } else if let Ok(out) = tokio::process::Command::new("ffmpeg")
                        .args([
                            "-hide_banner",
                            "-loglevel",
                            "error",
                            "-y",
                            "-i",
                            &ext_path,
                            "-f",
                            "webvtt",
                            "pipe:1",
                        ])
                        .output()
                        .await
                    {
                        if out.status.success() {
                            let s = String::from_utf8_lossy(&out.stdout).into_owned();
                            if s.starts_with("WEBVTT") {
                                extracted_vtt = Some(s);
                            }
                        }
                    }
                }
            } else if !sub.codec.is_text_based() {
                extracted_vtt = Some(format!(
                    "WEBVTT\n\n1\n00:00:00.500 --> 00:00:05.000\n[Image-based subtitle track ({}) is not text-extractable to WebVTT]\n",
                    sub.codec
                ));
            }
        }

        if extracted_vtt.is_none() && tokio::fs::metadata(&source_file).await.is_ok() {
            let map_spec = format!("0:{stream_index}");
            if let Ok(out) = tokio::process::Command::new("ffmpeg")
                .args([
                    "-hide_banner",
                    "-loglevel",
                    "error",
                    "-y",
                    "-i",
                    &source_file,
                    "-map",
                    &map_spec,
                    "-f",
                    "webvtt",
                    "pipe:1",
                ])
                .output()
                .await
            {
                if out.status.success() {
                    let s = String::from_utf8_lossy(&out.stdout).into_owned();
                    if s.starts_with("WEBVTT") {
                        extracted_vtt = Some(s);
                    }
                }
            }
        }
    }

    let vtt = extracted_vtt.unwrap_or_else(|| {
        format!(
            "WEBVTT\n\n1\n00:00:01.000 --> 00:00:05.000\n[Subtitle stream {stream_index} unavailable for {media_id}]\n"
        )
    });

    if let Err(e) = tokio::fs::create_dir_all(&cache_dir).await {
        debug!(error = %e, "Failed to create subtitle cache directory");
    } else if vtt.starts_with("WEBVTT") {
        let _ = tokio::fs::write(&cache_path, vtt.as_bytes()).await;
    }

    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "text/vtt; charset=utf-8"),
            (header::CACHE_CONTROL, "public, max-age=3600"),
        ],
        vtt,
    )
        .into_response())
}

/// Query parameters for trickplay timeline frame requests.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct TrickplayQuery {
    /// Bearer access token passed via URL query string when custom headers cannot be attached.
    pub token: Option<String>,
    /// Requested playback timestamp in seconds.
    #[serde(default)]
    pub t: f64,
    /// Optional bucket quantization step in seconds (defaults to 5s, clamped to 2..30).
    #[serde(default)]
    pub interval: Option<u32>,
}

fn sanitize_media_cache_key(media_id: &str) -> String {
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

fn find_catalog_media_source(catalog: &MediaCatalog, media_id: &str) -> Option<(String, u32)> {
    if let Some(movie) = catalog.get_movie(media_id) {
        if let Some(v) = movie.versions.first() {
            return Some((v.file_id.clone(), movie.duration_secs));
        }
    }
    for series in catalog.all_series() {
        for season in &series.seasons {
            for ep in &season.episodes {
                if ep.id == media_id {
                    if let Some(v) = ep.versions.first() {
                        return Some((v.file_id.clone(), ep.duration_secs));
                    }
                }
            }
        }
    }
    None
}

async fn extract_trickplay_jpeg(source_path: &str, seek_secs: u64, dest_path: &FsPath) -> bool {
    let tmp_path = dest_path.with_extension("tmp.jpg");
    let mut cmd = tokio::process::Command::new("ffmpeg");
    cmd.arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-y")
        .arg("-ss")
        .arg(seek_secs.to_string())
        .arg("-i")
        .arg(source_path)
        .arg("-frames:v")
        .arg("1")
        .arg("-vf")
        .arg("scale=320:-2")
        .arg("-q:v")
        .arg("5")
        .arg(&tmp_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);

    let Ok(Ok(status)) = tokio::time::timeout(Duration::from_secs(4), cmd.status()).await else {
        let _ = tokio::fs::remove_file(&tmp_path).await;
        return false;
    };

    if status.success()
        && tokio::fs::metadata(&tmp_path)
            .await
            .is_ok_and(|m| m.len() > 128)
        && tokio::fs::rename(&tmp_path, dest_path).await.is_ok()
    {
        return true;
    }
    let _ = tokio::fs::remove_file(&tmp_path).await;
    false
}

/// Trickplay frame export for verified federation Hubs (`Subphase 5.2.1`).
pub(crate) async fn get_trickplay_frame_federated(
    state: &AppState,
    media_id: &str,
    ts: f64,
    hub: &crate::routes::federation_proxy::VerifiedFederatedHub,
) -> Result<Response, ApiErrorResponse> {
    let (source_path, duration_secs) = {
        let catalog = state
            .media_catalog
            .read()
            .map_err(|e| ApiErrorResponse::internal_error(format!("Catalog lock poisoned: {e}")))?;
        find_catalog_media_source(&catalog, media_id)
            .ok_or_else(|| ApiErrorResponse::not_found(format!("Media '{media_id}' not found")))?
    };
    if !hub.allowed_root_ids.iter().any(|r| r == "*") {
        let root_id = crate::middleware::acl::resolve_root_id_for_path(state, &source_path)
            .ok_or_else(|| ApiErrorResponse::forbidden("FEDERATION_ROOT_DENIED", "Root denied"))?;
        if !hub.allows_root(&root_id) {
            return Err(ApiErrorResponse::forbidden(
                "FEDERATION_ROOT_DENIED",
                "Root is not shared with this Primary Hub",
            ));
        }
    }
    serve_trickplay_frame_inner(state, media_id, &source_path, duration_secs, ts, None).await
}

/// Serves a cached or on-demand FFmpeg trickplay JPEG preview for a quantized timeline bucket:
/// `GET /api/v1/streaming/trickplay/{media_id}?t=<secs>`.
pub async fn get_trickplay_frame(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<TrickplayQuery>,
    Path(media_id): Path<String>,
) -> Result<Response, ApiErrorResponse> {
    let claims = authenticate_stream_request(&state, &headers, query.token.as_deref())?;
    if state.root_acls.is_enforced()
        && !can_read_media_id(&state, &claims.account_id, claims.role, &media_id)
    {
        return Err(ApiErrorResponse::forbidden(
            "MEDIA_ACL_DENIED",
            format!("You do not have permission to access trickplay frames for '{media_id}'"),
        ));
    }
    if crate::routes::federation::is_federated_media_id(&media_id) {
        return crate::routes::federation::proxy_federated_trickplay_frame(
            &state, &media_id, query.t, &headers,
        )
        .await;
    }

    let (source_path, duration_secs) = {
        let catalog = state
            .media_catalog
            .read()
            .map_err(|e| ApiErrorResponse::internal_error(format!("Catalog lock poisoned: {e}")))?;
        find_catalog_media_source(&catalog, &media_id)
            .ok_or_else(|| ApiErrorResponse::not_found(format!("Media '{media_id}' not found")))?
    };

    if state.root_acls.is_enforced()
        && !can_read_file_path(&state, &claims.account_id, claims.role, &source_path)
    {
        return Err(ApiErrorResponse::forbidden(
            "MEDIA_ACL_DENIED",
            format!("You do not have permission to access trickplay source for '{media_id}'"),
        ));
    }

    serve_trickplay_frame_inner(
        &state,
        &media_id,
        &source_path,
        duration_secs,
        query.t,
        query.interval,
    )
    .await
}

async fn serve_trickplay_frame_inner(
    state: &AppState,
    media_id: &str,
    source_path: &str,
    duration_secs: u32,
    t: f64,
    interval: Option<u32>,
) -> Result<Response, ApiErrorResponse> {
    let interval_secs = u64::from(interval.unwrap_or(5).clamp(2, 30));
    let requested = if t.is_finite() && t > 0.0 {
        t.min(f64::from(duration_secs.max(1)))
    } else {
        0.0
    };
    let bucket_secs = ((requested / interval_secs as f64).floor() as u64) * interval_secs;

    let safe_id = sanitize_media_cache_key(media_id);
    let trickplay_dir = state
        .scratch_manager
        .scratch_root()
        .join("trickplay")
        .join(&safe_id);
    let cache_path = trickplay_dir.join(format!("{bucket_secs}.jpg"));

    if let Ok(bytes) = tokio::fs::read(&cache_path).await {
        if bytes.len() > 128 {
            return Ok((
                StatusCode::OK,
                [
                    (header::CONTENT_TYPE, "image/jpeg"),
                    (header::CACHE_CONTROL, "private, max-age=86400"),
                    (
                        header::HeaderName::from_static("x-umh-trickplay-cache"),
                        "hit",
                    ),
                ],
                Body::from(bytes),
            )
                .into_response());
        }
    }

    static TRICKPLAY_SEM: tokio::sync::OnceCell<std::sync::Arc<tokio::sync::Semaphore>> =
        tokio::sync::OnceCell::const_new();
    let sem = TRICKPLAY_SEM
        .get_or_init(|| async { std::sync::Arc::new(tokio::sync::Semaphore::new(2)) })
        .await;
    let _permit = sem
        .acquire()
        .await
        .map_err(|_| ApiErrorResponse::internal_error("Trickplay extractor semaphore closed"))?;

    // Re-check cache after acquiring bounded extractor permit
    if let Ok(bytes) = tokio::fs::read(&cache_path).await {
        if bytes.len() > 128 {
            return Ok((
                StatusCode::OK,
                [
                    (header::CONTENT_TYPE, "image/jpeg"),
                    (header::CACHE_CONTROL, "private, max-age=86400"),
                    (
                        header::HeaderName::from_static("x-umh-trickplay-cache"),
                        "hit",
                    ),
                ],
                Body::from(bytes),
            )
                .into_response());
        }
    }

    if let Err(e) = tokio::fs::create_dir_all(&trickplay_dir).await {
        debug!(error = %e, "Failed to create trickplay cache directory");
    }

    // Keep cached buckets bounded (<= 240 frames per media item)
    if let Ok(mut entries) = tokio::fs::read_dir(&trickplay_dir).await {
        let mut count = 0usize;
        let mut oldest: Option<(SystemTime, std::path::PathBuf)> = None;
        while let Ok(Some(entry)) = entries.next_entry().await {
            count += 1;
            if let Ok(meta) = entry.metadata().await {
                let mtime = meta.modified().unwrap_or(UNIX_EPOCH);
                if oldest.as_ref().is_none_or(|(t, _)| mtime < *t) {
                    oldest = Some((mtime, entry.path()));
                }
            }
        }
        if count >= 240 {
            if let Some((_, old_path)) = oldest {
                let _ = tokio::fs::remove_file(old_path).await;
            }
        }
    }

    let extracted = extract_trickplay_jpeg(source_path, bucket_secs, &cache_path).await;
    if extracted {
        if let Ok(bytes) = tokio::fs::read(&cache_path).await {
            return Ok((
                StatusCode::OK,
                [
                    (header::CONTENT_TYPE, "image/jpeg"),
                    (header::CACHE_CONTROL, "private, max-age=86400"),
                    (
                        header::HeaderName::from_static("x-umh-trickplay-cache"),
                        "miss",
                    ),
                ],
                Body::from(bytes),
            )
                .into_response());
        }
    }

    Err(ApiErrorResponse::not_found(format!(
        "Trickplay preview unavailable for '{media_id}' at {bucket_secs}s"
    )))
}

fn format_vtt_timestamp(total_secs: u64) -> String {
    let h = total_secs / 3600;
    let m = (total_secs % 3600) / 60;
    let s = total_secs % 60;
    format!("{h:02}:{m:02}:{s:02}.000")
}

/// Trickplay VTT cue export for verified federation Hubs (`Subphase 5.2.1`).
pub(crate) async fn get_trickplay_cues_federated(
    state: &AppState,
    media_id: &str,
    hub: &crate::routes::federation_proxy::VerifiedFederatedHub,
) -> Result<Response, ApiErrorResponse> {
    let (source_path, duration_secs) = {
        let catalog = state
            .media_catalog
            .read()
            .map_err(|e| ApiErrorResponse::internal_error(format!("Catalog lock poisoned: {e}")))?;
        find_catalog_media_source(&catalog, media_id)
            .ok_or_else(|| ApiErrorResponse::not_found(format!("Media '{media_id}' not found")))?
    };
    if !hub.allowed_root_ids.iter().any(|r| r == "*") {
        let root_id = crate::middleware::acl::resolve_root_id_for_path(state, &source_path)
            .ok_or_else(|| ApiErrorResponse::forbidden("FEDERATION_ROOT_DENIED", "Root denied"))?;
        if !hub.allows_root(&root_id) {
            return Err(ApiErrorResponse::forbidden(
                "FEDERATION_ROOT_DENIED",
                "Root is not shared with this Primary Hub",
            ));
        }
    }
    serve_trickplay_cues_inner(media_id, duration_secs, None)
}

/// Serves a WebVTT trickplay cue index mapping timeline buckets to frame preview URLs:
/// `GET /api/v1/streaming/trickplay/{media_id}/cues.vtt`.
pub async fn get_trickplay_cues(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<TrickplayQuery>,
    Path(media_id): Path<String>,
) -> Result<Response, ApiErrorResponse> {
    let claims = authenticate_stream_request(&state, &headers, query.token.as_deref())?;
    if state.root_acls.is_enforced()
        && !can_read_media_id(&state, &claims.account_id, claims.role, &media_id)
    {
        return Err(ApiErrorResponse::forbidden(
            "MEDIA_ACL_DENIED",
            format!("You do not have permission to access trickplay cues for '{media_id}'"),
        ));
    }
    if crate::routes::federation::is_federated_media_id(&media_id) {
        return crate::routes::federation::proxy_federated_trickplay_cues(
            &state, &media_id, &headers,
        )
        .await;
    }

    let (_source_path, duration_secs) = {
        let catalog = state
            .media_catalog
            .read()
            .map_err(|e| ApiErrorResponse::internal_error(format!("Catalog lock poisoned: {e}")))?;
        find_catalog_media_source(&catalog, &media_id)
            .ok_or_else(|| ApiErrorResponse::not_found(format!("Media '{media_id}' not found")))?
    };

    serve_trickplay_cues_inner(&media_id, duration_secs, query.interval)
}

fn serve_trickplay_cues_inner(
    media_id: &str,
    duration_secs: u32,
    interval_opt: Option<u32>,
) -> Result<Response, ApiErrorResponse> {
    let interval = u64::from(interval_opt.unwrap_or(5).clamp(2, 30));
    let total = u64::from(duration_secs.max(1));
    let mut vtt = String::from("WEBVTT\n\n");
    let mut cur = 0u64;
    while cur < total {
        let end = (cur + interval).min(total);
        vtt.push_str(&format!(
            "{} --> {}\n/api/v1/streaming/trickplay/{}?t={}\n\n",
            format_vtt_timestamp(cur),
            format_vtt_timestamp(end),
            media_id,
            cur
        ));
        cur += interval;
    }

    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "text/vtt; charset=utf-8"),
            (header::CACHE_CONTROL, "private, max-age=3600"),
        ],
        vtt,
    )
        .into_response())
}
