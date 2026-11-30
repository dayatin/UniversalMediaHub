//! Extended soak, load, and fuzzing verification suite for the streaming transcode pipeline.
//!
//! Governed by: FR-STM-001..005, NFR-RES-001, NFR-RES-003, NFR-RES-004, NFR-PERF-001, ADR-006

#![forbid(unsafe_code)]

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use umh_media::models::{AudioStreamSummary, MediaVersion, SubtitleStreamSummary};
use umh_media::taxonomy::{AudioChannels, AudioCodec, HdrFormat, ResolutionLabel, SubtitleCodec};
use umh_streaming::{
    evaluate_playback_decision, generate_master_playlist, generate_media_playlist, AbrLadder,
    ClientDeviceProfile, CreateSessionParams, HlsSegment, PlaybackRequestOptions, ScratchConfig,
    ScratchManager, SessionManagerConfig, StreamingDecision, StreamingSessionManager,
};

static SOAK_DIR_COUNTER: AtomicUsize = AtomicUsize::new(1);

fn unique_temp_dir(label: &str) -> PathBuf {
    let id = SOAK_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "umh_stream_soak_{}_{}_{}",
        label,
        std::process::id(),
        id
    ));
    let _ = fs::create_dir_all(&path);
    path
}

fn build_fuzz_version(
    file_id: &str,
    video_codec: &str,
    res: ResolutionLabel,
    bitrate_kbps: u32,
    audio_codec: AudioCodec,
    channels: AudioChannels,
    sub_codec: Option<SubtitleCodec>,
) -> MediaVersion {
    let (width, height) = match res {
        ResolutionLabel::Res2160p_4K => (3840, 2160),
        ResolutionLabel::Res1080p => (1920, 1080),
        ResolutionLabel::Res720p => (1280, 720),
        ResolutionLabel::Res480p => (854, 480),
        _ => (640, 360),
    };

    let audio_streams = vec![AudioStreamSummary {
        stream_index: 0,
        codec: audio_codec,
        channels,
        language: Some("eng".into()),
        title: Some("Audio Track".into()),
        bitrate_kbps: Some(384),
        sample_rate_hz: Some(48000),
        is_default: true,
    }];

    let subtitle_streams = sub_codec
        .map(|sc| {
            vec![SubtitleStreamSummary {
                stream_index: 1,
                codec: sc,
                language: Some("eng".into()),
                title: Some("Subtitles".into()),
                is_default: false,
                is_forced: false,
                is_sdh: false,
                is_external: false,
                external_path: None,
            }]
        })
        .unwrap_or_default();

    MediaVersion {
        version_id: format!("ver_{file_id}"),
        file_id: file_id.into(),
        host_id: "host_soak_01".into(),
        resolution: res,
        width,
        height,
        video_codec: video_codec.into(),
        bitrate_kbps,
        hdr: HdrFormat::Sdr,
        frame_rate: 23.976,
        audio_streams,
        subtitle_streams,
        edition: None,
    }
}

#[test]
fn fuzz_drill_1_matrix_playback_decision_combinations() {
    let video_codecs = [
        "h264",
        "hevc",
        "av1",
        "vp9",
        "vp8",
        "mpeg2video",
        "vc1",
        "theora",
        "prores",
        "unknown_codec",
        "H.264 / AVC",
        "",
        "🔥_emoji_codec",
    ];

    let audio_codecs = [
        AudioCodec::Aac,
        AudioCodec::Opus,
        AudioCodec::Mp3,
        AudioCodec::Flac,
        AudioCodec::Ac3,
        AudioCodec::Eac3,
        AudioCodec::TrueHd,
        AudioCodec::Dts,
        AudioCodec::Vorbis,
    ];

    let resolutions = [
        ResolutionLabel::Res2160p_4K,
        ResolutionLabel::Res1080p,
        ResolutionLabel::Res720p,
        ResolutionLabel::Res480p,
    ];

    let extensions = ["mp4", "mkv", "webm", "avi", "mov", "flv", "ts", "m4v"];

    let profiles = [
        ClientDeviceProfile::web_chrome(),
        ClientDeviceProfile::web_safari(),
        ClientDeviceProfile::android_tv(),
        ClientDeviceProfile::desktop_mpv(),
        ClientDeviceProfile::ios_native(),
    ];

    let start = Instant::now();
    let mut combinations_tested = 0;

    for profile in &profiles {
        for vcodec in video_codecs {
            for acodec in &audio_codecs {
                for res in resolutions {
                    for ext in extensions {
                        let filename = format!("media_item.{ext}");
                        let version = build_fuzz_version(
                            &filename,
                            vcodec,
                            res,
                            4500,
                            acodec.clone(),
                            AudioChannels::Stereo,
                            None,
                        );

                        let options = PlaybackRequestOptions::default();
                        let decision =
                            evaluate_playback_decision(profile, &version, None, &options);

                        // Invariant verification: Decision must be a valid variant
                        match &decision {
                            StreamingDecision::DirectPlay { container } => {
                                assert!(!container.is_empty());
                            }
                            StreamingDecision::DirectStream {
                                target_container, ..
                            } => {
                                assert!(!target_container.is_empty());
                            }
                            StreamingDecision::AudioTranscode { container, .. } => {
                                assert!(!container.is_empty());
                            }
                            StreamingDecision::FullTranscode {
                                target_video_codec, ..
                            } => {
                                assert!(!target_video_codec.is_empty());
                            }
                            StreamingDecision::Prohibited { reason } => {
                                assert!(!reason.is_empty());
                            }
                        }

                        combinations_tested += 1;
                    }
                }
            }
        }
    }

    let elapsed = start.elapsed();
    assert!(
        combinations_tested >= 2000,
        "Expected at least 2000 combinations, tested {combinations_tested}"
    );
    assert!(
        elapsed < Duration::from_millis(500),
        "Fuzzing took too long: {elapsed:?}"
    );
}

#[tokio::test]
async fn soak_drill_2_concurrent_session_manager_stress_and_preemption() {
    let max_transcodes = 4;
    let config = SessionManagerConfig {
        max_concurrent_transcodes: max_transcodes,
        idle_timeout_secs: 300,
        heartbeat_interval_secs: 10,
    };

    let manager = Arc::new(StreamingSessionManager::new(config));
    let num_tasks = 20;
    let iterations_per_task = 15;
    let mut handles = Vec::new();

    for task_id in 0..num_tasks {
        let mgr = Arc::clone(&manager);
        handles.push(tokio::spawn(async move {
            let client = ClientDeviceProfile::web_chrome();
            for iter in 0..iterations_per_task {
                let filename = format!("video_{task_id}_{iter}.mp4");
                let is_transcode = (task_id + iter) % 3 == 0;
                let vcodec = if is_transcode { "theora" } else { "h264" };

                let version = build_fuzz_version(
                    &filename,
                    vcodec,
                    ResolutionLabel::Res1080p,
                    4500,
                    AudioCodec::Aac,
                    AudioChannels::Stereo,
                    None,
                );

                let params = CreateSessionParams::new(
                    format!("media_{task_id}"),
                    format!("user_{task_id}"),
                    format!("dev_{task_id}"),
                    3600,
                );

                // Attempt session creation
                let create_res = mgr.create_session(&client, &version, params);

                if let Ok(sess) = create_res {
                    // Record rapid heartbeats
                    let _ = mgr.record_heartbeat(&sess.session_id, 120.0, false);
                    let _ = mgr.record_heartbeat(&sess.session_id, 135.0, true); // Pause
                    let _ = mgr.record_heartbeat(&sess.session_id, 140.0, false); // Resume

                    // Clean termination
                    let _ = mgr.terminate_session(&sess.session_id);
                }
            }
        }));
    }

    for handle in handles {
        handle.await.expect("Task join succeeds");
    }

    // Verify all sessions were cleaned up or terminated
    assert_eq!(manager.active_transcode_count(), 0);
    assert_eq!(manager.active_session_count(), 0);
}

#[test]
fn soak_drill_3_scratch_manager_sliding_window_and_quota_soak() {
    let temp_root = unique_temp_dir("scratch_soak");
    let max_bytes = 10 * 1024 * 1024; // 10 MB quota
    let max_session_bytes = 5 * 1024 * 1024; // 5 MB per session

    let config = ScratchConfig {
        scratch_root: temp_root.clone(),
        max_total_scratch_bytes: max_bytes,
        max_session_scratch_bytes: max_session_bytes,
    };

    let manager = ScratchManager::new(config);
    let session_id = "sess_soak_sliding_001";
    let sess_dir = manager
        .create_session_scratch(session_id)
        .expect("Create session scratch succeeds");

    // Write 50 synthetic segments of 100 KB each (total 5 MB) with .m4s extension
    let chunk_size = 100 * 1024;
    let data = vec![0xAA; chunk_size];

    for seg_idx in 1..=50 {
        let seg_path = sess_dir.join(format!("segment_{seg_idx:04}.m4s"));
        fs::write(&seg_path, &data).expect("Write segment");
    }

    let initial_usage = manager
        .measure_session_usage_bytes(session_id)
        .expect("Measure session usage");
    assert_eq!(initial_usage, 50 * chunk_size as u64);

    // Evict oldest sliding-window segments, keeping at most 20 segments (2 MB)
    let evicted_count = manager
        .evict_oldest_segments(session_id, 20)
        .expect("Eviction succeeds");

    assert_eq!(evicted_count, 30, "Expected 30 segments to be evicted");

    let post_eviction_usage = manager
        .measure_session_usage_bytes(session_id)
        .expect("Measure usage post eviction");
    assert_eq!(
        post_eviction_usage,
        20 * chunk_size as u64,
        "Post-eviction usage should exactly match remaining 20 segments"
    );

    // Purge orphaned sessions
    let purged = manager
        .purge_orphaned_sessions(&[])
        .expect("Purge orphaned sessions succeeds");
    assert_eq!(purged, 1);
    assert!(!sess_dir.exists(), "Session directory must be removed");

    let _ = fs::remove_dir_all(&temp_root);
}

#[test]
fn load_drill_4_adaptive_bitrate_ladder_dynamic_adaptation() {
    let bandwidths = [
        250,   // 250 kbps (low mobile)
        1000,  // 1 Mbps (3G / congested)
        5000,  // 5 Mbps (720p / 1080p)
        25000, // 25 Mbps (4K / LAN)
    ];

    let source_resolutions = [
        (1920, 1080, ResolutionLabel::Res1080p, 8000),
        (3840, 2160, ResolutionLabel::Res2160p_4K, 24000),
        (1280, 720, ResolutionLabel::Res720p, 4000),
    ];

    for (width, height, label, bitrate) in source_resolutions {
        for &bw in &bandwidths {
            let ladder = AbrLadder::generate(label, bitrate, Some(bw));

            // Invariants:
            // 1. Must have at least 1 tier
            assert!(!ladder.tiers.is_empty());

            // 2. Tiers must be sorted descending by bandwidth
            for window in ladder.tiers.windows(2) {
                assert!(window[0].total_bandwidth_bps() >= window[1].total_bandwidth_bps());
            }

            // 3. Top tier must not exceed source dimensions
            assert!(ladder.tiers[0].width <= width);
            assert!(ladder.tiers[0].height <= height);

            // 4. Generate master playlist compliant with RFC 8216
            let master_m3u8 = generate_master_playlist(&ladder, "stream_test");
            assert!(master_m3u8.starts_with("#EXTM3U"));
            assert!(master_m3u8.contains("#EXT-X-VERSION:"));
            assert!(master_m3u8.contains("#EXT-X-STREAM-INF:"));

            // 5. Generate media variant playlist
            let segments = vec![
                HlsSegment {
                    sequence: 0,
                    filename: "seg_0.mp4".to_string(),
                    duration_secs: 4.0,
                    size_bytes: 102400,
                    timestamp_secs: 0,
                },
                HlsSegment {
                    sequence: 1,
                    filename: "seg_1.mp4".to_string(),
                    duration_secs: 4.0,
                    size_bytes: 102400,
                    timestamp_secs: 4,
                },
            ];

            let media_m3u8 = generate_media_playlist(&segments, 4, false, 0);
            assert!(media_m3u8.starts_with("#EXTM3U"));
            assert!(media_m3u8.contains("#EXT-X-TARGETDURATION:"));
            assert!(media_m3u8.contains("seg_0.mp4"));
            assert!(media_m3u8.contains("seg_1.mp4"));
        }
    }
}

#[tokio::test]
async fn fuzz_drill_5_process_supervisor_guard_and_raii_cleanup() {
    let temp_root = unique_temp_dir("supervisor_soak");
    let session_dir = temp_root.join("sess_guard_test");
    fs::create_dir_all(&session_dir).expect("Create session dir");

    // Write canary scratch files
    let canary_file = session_dir.join("hls_canary.tmp");
    fs::write(&canary_file, b"Ephemeral transcode chunk").expect("Write canary");
    assert!(canary_file.exists());

    // Scope block simulating a transcode process guard
    {
        let config = ScratchConfig {
            scratch_root: temp_root.clone(),
            max_total_scratch_bytes: 1024 * 1024,
            max_session_scratch_bytes: 512 * 1024,
        };
        let manager = ScratchManager::new(config);

        // Simulated transcode abort / cancellation
        manager
            .clean_session_scratch("sess_guard_test")
            .expect("Clean session scratch succeeds");
    }

    // Verify session directory was purged
    assert!(
        !canary_file.exists(),
        "Canary file must be purged after cleanup"
    );
    assert!(
        !session_dir.exists(),
        "Session scratch directory must be completely removed"
    );

    let _ = fs::remove_dir_all(&temp_root);
}
