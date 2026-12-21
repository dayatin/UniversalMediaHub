//! `umh-streaming`: Deterministic 4-stage playback decision cascade, session manager, and streaming pipeline for Universal Media Hub.
//!
//! Governed by: `FR-STM-001`, `FR-STM-002`, `FR-STM-003`, `FR-STM-004`, `FR-STM-005`, `NFR-RES-001`, `NFR-RES-003`, `NFR-RES-004`, `ADR-006`.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod abr;
pub mod audio;
pub mod cache;
pub mod error;
pub mod hls;
pub mod hwaccel;
pub mod matrix;
pub mod remux;
pub mod replica_failover;
pub mod scratch;
pub mod session;
pub mod supervisor;
pub mod transcode;

pub use abr::{
    cmaf_rfc6381_video_codec, generate_cmaf_media_playlist, generate_master_playlist,
    generate_media_playlist, AbrLadder, AbrTier, HlsSegment, DEFAULT_CMAF_INIT_FILENAME,
    DEFAULT_HLS_SEGMENT_DURATION_SECS, DEFAULT_HLS_TARGET_DURATION_SECS,
};
pub use audio::{
    build_audio_transcode_args, AudioTranscodeCommandRunner, AudioTranscodeOptions,
    AudioTranscodePipeline, MockAudioTranscodeRunner, ProcessAudioTranscodeRunner,
    DEFAULT_AUDIO_TRANSCODE_BITRATE_KBPS,
};
pub use cache::{
    SegmentCacheConfig, SegmentCacheStats, TranscodeSegmentCache, DEFAULT_TRANSCODE_CACHE_MB,
    MAX_TRANSCODE_CACHE_MB,
};
pub use error::{Result, StreamingError};
pub use hls::{
    build_hls_direct_stream_cmaf_args, build_hls_transcode_args, HlsDirectStreamCmafOptions,
    HlsStreamSession, HlsTranscodeOptions,
};
pub use hwaccel::{
    resolved_ffmpeg_path, resolved_vaapi_device, HwAccelCapabilities, HwAccelDetector,
    HwAccelProbeRunner, HwAccelType, MockHwAccelProbeRunner, ProcessHwAccelProbeRunner,
    StartupGpuProbeReport, ToneMappingAlgorithm, DEFAULT_VAAPI_DEVICE,
};
pub use matrix::{
    evaluate_playback_decision, extract_container, normalize_video_codec, ClientDeviceProfile,
    ClientPlatform, PlaybackRequestOptions, StreamingDecision,
};
pub use remux::{
    build_remux_args, MockRemuxRunner, ProcessRemuxRunner, RemuxCommandRunner, RemuxOptions,
    RemuxPipeline,
};
pub use replica_failover::{
    rank_media_replicas, MediaReplicaCandidate, MultiSourceFailoverCoordinator,
    PlaybackFailoverContext, ReplicaAvailability, ReplicaFailoverDecision, ReplicaTransportTier,
};
pub use scratch::{
    ScratchConfig, ScratchManager, DEFAULT_MAX_SESSION_SCRATCH_BYTES,
    DEFAULT_MAX_TOTAL_SCRATCH_BYTES,
};
pub use session::{
    CreateSessionParams, SessionManagerConfig, SessionState, StreamingSession,
    StreamingSessionManager, DEFAULT_HEARTBEAT_INTERVAL_SECS, DEFAULT_IDLE_TIMEOUT_SECS,
    DEFAULT_MAX_CONCURRENT_TRANSCODES,
};
pub use supervisor::{
    sanitize_arg, OutputDestination, ProcessConfig, TargetContainer, TranscodeProcessGuard,
};
pub use transcode::{
    build_full_transcode_args, build_hdr_to_sdr_filter_chain, requires_hdr_to_sdr,
    FullTranscodeOptions, MockTranscodeRunner, ProcessTranscodeRunner, TranscodeCommandRunner,
    TranscodePipeline,
};
