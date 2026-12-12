//! Integration tests for streaming pipeline, Direct Play matrix, and session manager (`FR-STM-001`, `ADR-006`, `NFR-RES-001`, `NFR-RES-003`).

#![forbid(unsafe_code)]

use umh_media::models::{AudioStreamSummary, MediaVersion, SubtitleStreamSummary};
use umh_media::taxonomy::{AudioChannels, AudioCodec, HdrFormat, ResolutionLabel, SubtitleCodec};
use umh_streaming::{
    evaluate_playback_decision, ClientDeviceProfile, CreateSessionParams, PlaybackRequestOptions,
    SessionManagerConfig, SessionState, StreamingDecision, StreamingError, StreamingSessionManager,
};

/// Helper to build a synthetic MediaVersion for testing.
#[allow(clippy::too_many_arguments)]
fn make_test_version(
    file_id: &str,
    video_codec: &str,
    resolution: ResolutionLabel,
    hdr: HdrFormat,
    bitrate_kbps: u32,
    audio_codec: AudioCodec,
    audio_channels: AudioChannels,
    subtitle_codec: Option<SubtitleCodec>,
) -> MediaVersion {
    let (width, height) = match resolution {
        ResolutionLabel::Res2160p_4K => (3840, 2160),
        ResolutionLabel::Res1080p => (1920, 1080),
        ResolutionLabel::Res720p => (1280, 720),
        ResolutionLabel::Res480p => (854, 480),
        _ => (1920, 1080),
    };

    let audio_streams = vec![AudioStreamSummary {
        stream_index: 0,
        codec: audio_codec,
        channels: audio_channels,
        language: Some("eng".into()),
        title: Some("Main Audio".into()),
        bitrate_kbps: Some(384),
        sample_rate_hz: Some(48000),
        is_default: true,
    }];

    let subtitle_streams = if let Some(sub) = subtitle_codec {
        vec![SubtitleStreamSummary {
            stream_index: 1,
            codec: sub,
            language: Some("eng".into()),
            title: Some("English".into()),
            is_default: false,
            is_forced: false,
            is_sdh: false,
            is_external: false,
            external_path: None,
        }]
    } else {
        vec![]
    };

    MediaVersion {
        version_id: format!("ver_{file_id}"),
        file_id: file_id.into(),
        host_id: "host_local_01".into(),
        resolution,
        width,
        height,
        video_codec: video_codec.into(),
        bitrate_kbps,
        hdr,
        frame_rate: 23.976,
        audio_streams,
        subtitle_streams,
        edition: None,
    }
}

#[test]
fn test_stage1_direct_play_web_chrome_mp4_h264_aac() {
    let client = ClientDeviceProfile::web_chrome();
    let version = make_test_version(
        "movie.mp4",
        "h264",
        ResolutionLabel::Res1080p,
        HdrFormat::Sdr,
        4500,
        AudioCodec::Aac,
        AudioChannels::Stereo,
        None,
    );

    let options = PlaybackRequestOptions::default();
    let decision = evaluate_playback_decision(&client, &version, None, &options);

    assert!(decision.is_direct_play());
    match decision {
        StreamingDecision::DirectPlay { container } => {
            assert_eq!(container, "mp4");
        }
        _ => panic!("Expected DirectPlay"),
    }
}

#[test]
fn test_stage1_direct_play_android_tv_mkv_hevc_truehd_pgs() {
    let client = ClientDeviceProfile::android_tv();
    let version = make_test_version(
        "blockbuster.mkv",
        "hevc",
        ResolutionLabel::Res2160p_4K,
        HdrFormat::Hdr10,
        22000,
        AudioCodec::TrueHd,
        AudioChannels::Surround71,
        Some(SubtitleCodec::Pgs),
    );

    let options = PlaybackRequestOptions {
        selected_subtitle_index: Some(1),
        ..Default::default()
    };
    let decision = evaluate_playback_decision(&client, &version, None, &options);

    assert!(decision.is_direct_play());
    match decision {
        StreamingDecision::DirectPlay { container } => {
            assert_eq!(container, "mkv");
        }
        _ => panic!("Expected DirectPlay on Android TV"),
    }
}

#[test]
fn test_stage2_direct_stream_remux_safari_mkv_to_mp4() {
    // Safari supports H.264 and AAC, but cannot parse the MKV container
    let client = ClientDeviceProfile::web_safari();
    let version = make_test_version(
        "documentary.mkv",
        "h264",
        ResolutionLabel::Res1080p,
        HdrFormat::Sdr,
        5000,
        AudioCodec::Aac,
        AudioChannels::Stereo,
        None,
    );

    let options = PlaybackRequestOptions::default();
    let decision = evaluate_playback_decision(&client, &version, None, &options);

    assert!(decision.is_direct_stream());
    match decision {
        StreamingDecision::DirectStream {
            source_container,
            target_container,
            ..
        } => {
            assert_eq!(source_container, "mkv");
            assert_eq!(target_container, "mp4");
        }
        _ => panic!("Expected DirectStream remux"),
    }
}

#[test]
fn test_stage3_audio_transcode_chrome_mp4_truehd_to_aac() {
    // Chrome supports MP4 container and H.264 video, but TrueHD 7.1 must be transcoded to stereo AAC
    let client = ClientDeviceProfile::web_chrome();
    let version = make_test_version(
        "concert.mp4",
        "h264",
        ResolutionLabel::Res1080p,
        HdrFormat::Sdr,
        6000,
        AudioCodec::TrueHd,
        AudioChannels::Surround71,
        None,
    );

    let options = PlaybackRequestOptions::default();
    let decision = evaluate_playback_decision(&client, &version, None, &options);

    assert!(decision.is_audio_transcode());
    match decision {
        StreamingDecision::AudioTranscode {
            source_audio_codec,
            target_audio_codec,
            target_channels,
            container,
            ..
        } => {
            assert_eq!(source_audio_codec, AudioCodec::TrueHd);
            assert_eq!(target_audio_codec, AudioCodec::Aac);
            assert_eq!(target_channels, AudioChannels::Stereo);
            assert_eq!(container, "mp4");
        }
        _ => panic!("Expected AudioTranscode"),
    }
}

#[test]
fn test_stage4_full_transcode_codec_mismatch_hevc_on_chrome() {
    // Standard Chrome profile without HEVC support
    let client = ClientDeviceProfile::web_chrome();
    let version = make_test_version(
        "clip.mp4",
        "hevc",
        ResolutionLabel::Res1080p,
        HdrFormat::Sdr,
        4000,
        AudioCodec::Aac,
        AudioChannels::Stereo,
        None,
    );

    let options = PlaybackRequestOptions::default();
    let decision = evaluate_playback_decision(&client, &version, None, &options);

    assert!(decision.is_full_transcode());
    match decision {
        StreamingDecision::FullTranscode {
            target_video_codec,
            target_resolution,
            burn_in_subtitles,
            ..
        } => {
            assert_eq!(target_video_codec, "h264");
            assert_eq!(target_resolution, ResolutionLabel::Res1080p);
            assert!(!burn_in_subtitles);
        }
        _ => panic!("Expected FullTranscode for unsupported video codec"),
    }
}

#[test]
fn test_stage4_full_transcode_bandwidth_capping() {
    // 1080p 12 Mbps video requested over a 3 Mbps cellular connection
    let client = ClientDeviceProfile::desktop_mpv();
    let version = make_test_version(
        "epic_1080p.mkv",
        "h264",
        ResolutionLabel::Res1080p,
        HdrFormat::Sdr,
        12000,
        AudioCodec::Aac,
        AudioChannels::Stereo,
        None,
    );

    let options = PlaybackRequestOptions {
        bandwidth_limit_kbps: Some(3000),
        ..Default::default()
    };
    let decision = evaluate_playback_decision(&client, &version, None, &options);

    assert!(decision.is_full_transcode());
    match decision {
        StreamingDecision::FullTranscode {
            target_bitrate_kbps,
            ..
        } => {
            assert!(target_bitrate_kbps <= 3000);
        }
        _ => panic!("Expected FullTranscode for bandwidth limitation"),
    }
}

#[test]
fn test_stage4_full_transcode_bitmap_subtitle_burn_in() {
    // Web Chrome does not support PGS bitmap subtitles; burn-in is required
    let client = ClientDeviceProfile::web_chrome();
    let version = make_test_version(
        "anime.mp4",
        "h264",
        ResolutionLabel::Res1080p,
        HdrFormat::Sdr,
        5000,
        AudioCodec::Aac,
        AudioChannels::Stereo,
        Some(SubtitleCodec::Pgs),
    );

    let options = PlaybackRequestOptions {
        selected_subtitle_index: Some(1),
        ..Default::default()
    };
    let decision = evaluate_playback_decision(&client, &version, None, &options);

    assert!(decision.is_full_transcode());
    match decision {
        StreamingDecision::FullTranscode {
            burn_in_subtitles, ..
        } => {
            assert!(burn_in_subtitles, "PGS subtitle must trigger burn-in");
        }
        _ => panic!("Expected FullTranscode with burn-in"),
    }
}

#[test]
fn test_cpu_4k_transcode_prohibition_guardrail_nfr_res_003() {
    // 4K HEVC file requested on Web Chrome (no HEVC support) with CPU-only host (no GPU)
    let client = ClientDeviceProfile::web_chrome();
    let version = make_test_version(
        "nature_4k.mp4",
        "hevc",
        ResolutionLabel::Res2160p_4K,
        HdrFormat::Sdr,
        25000,
        AudioCodec::Aac,
        AudioChannels::Stereo,
        None,
    );

    let options = PlaybackRequestOptions {
        has_gpu_accel: false, // CPU-only host
        ..Default::default()
    };

    let decision = evaluate_playback_decision(&client, &version, None, &options);
    assert!(decision.is_prohibited());

    // When GPU acceleration is present, 4K transcode is allowed
    let options_gpu = PlaybackRequestOptions {
        has_gpu_accel: true,
        ..Default::default()
    };
    let decision_gpu = evaluate_playback_decision(&client, &version, None, &options_gpu);
    assert!(decision_gpu.is_full_transcode());
}

#[test]
fn test_session_manager_crud_and_heartbeats() {
    let mgr = StreamingSessionManager::with_default_limits();
    let client = ClientDeviceProfile::web_chrome();
    let version = make_test_version(
        "video.mp4",
        "h264",
        ResolutionLabel::Res1080p,
        HdrFormat::Sdr,
        4000,
        AudioCodec::Aac,
        AudioChannels::Stereo,
        None,
    );

    let params = CreateSessionParams::new("med_01", "prof_maya", "dev_chrome_win", 3600);
    let session = mgr
        .create_session(&client, &version, params)
        .expect("Session creation should succeed");

    assert!(session.is_alive());
    assert_eq!(session.state, SessionState::Active);
    assert_eq!(mgr.active_session_count(), 1);
    assert_eq!(mgr.active_transcode_count(), 0); // Direct play does not consume transcode slot

    // Record heartbeat
    mgr.record_heartbeat(&session.session_id, 120.5, false)
        .expect("Heartbeat should succeed");

    let fetched = mgr
        .get_session(&session.session_id)
        .expect("Lookup should succeed")
        .expect("Session should exist");
    assert_eq!(fetched.current_position_secs, 120.5);
    assert_eq!(fetched.state, SessionState::Active);

    // Pause stream
    mgr.record_heartbeat(&session.session_id, 130.0, true)
        .expect("Heartbeat pause should succeed");
    let paused = mgr
        .get_session(&session.session_id)
        .unwrap()
        .expect("Session exists");
    assert_eq!(paused.state, SessionState::Paused);

    // Terminate stream
    let terminated = mgr
        .terminate_session(&session.session_id)
        .expect("Termination should succeed");
    assert_eq!(terminated.state, SessionState::Terminated);
    assert_eq!(mgr.active_session_count(), 0);
}

#[test]
fn test_session_manager_transcode_concurrency_ceiling() {
    let config = SessionManagerConfig {
        max_concurrent_transcodes: 2,
        idle_timeout_secs: 60,
        heartbeat_interval_secs: 10,
    };
    let mgr = StreamingSessionManager::new(config);

    // Chrome profile needing video transcode (HEVC input on 1080p with GPU enabled)
    let client = ClientDeviceProfile::web_chrome();
    let version = make_test_version(
        "movie_hevc.mp4",
        "hevc",
        ResolutionLabel::Res1080p,
        HdrFormat::Sdr,
        5000,
        AudioCodec::Aac,
        AudioChannels::Stereo,
        None,
    );

    let opts = PlaybackRequestOptions {
        has_gpu_accel: true,
        ..Default::default()
    };

    // Slot 1
    let p1 = CreateSessionParams::new("m1", "p1", "d1", 1000).with_options(opts.clone());
    let s1 = mgr.create_session(&client, &version, p1).unwrap();
    assert!(s1.is_transcoding());
    assert_eq!(mgr.active_transcode_count(), 1);

    // Slot 2
    let p2 = CreateSessionParams::new("m2", "p2", "d2", 1000).with_options(opts.clone());
    let s2 = mgr.create_session(&client, &version, p2).unwrap();
    assert!(s2.is_transcoding());
    assert_eq!(mgr.active_transcode_count(), 2);

    // Slot 3 (Should exceed limit!)
    let p3 = CreateSessionParams::new("m3", "p3", "d3", 1000).with_options(opts);
    let err = mgr.create_session(&client, &version, p3).unwrap_err();
    match err {
        StreamingError::MaxTranscodeLimitReached { current, max } => {
            assert_eq!(current, 2);
            assert_eq!(max, 2);
        }
        _ => panic!("Expected MaxTranscodeLimitReached error"),
    }

    // Direct Play should still be accepted even when transcode ceiling is reached!
    let version_direct = make_test_version(
        "movie_h264.mp4",
        "h264",
        ResolutionLabel::Res1080p,
        HdrFormat::Sdr,
        4000,
        AudioCodec::Aac,
        AudioChannels::Stereo,
        None,
    );
    let p_dp = CreateSessionParams::new("m_dp", "p1", "d_dp", 1000);
    let s_dp = mgr
        .create_session(&client, &version_direct, p_dp)
        .expect("Direct Play must not be blocked by transcode ceiling");
    assert!(s_dp.decision.is_direct_play());
    assert_eq!(mgr.active_session_count(), 3);

    // Terminating slot 1 frees up capacity
    mgr.terminate_session(&s1.session_id).unwrap();
    assert_eq!(mgr.active_transcode_count(), 1);

    // Now slot 3 can succeed
    let p3_retry =
        CreateSessionParams::new("m3", "p3", "d3", 1000).with_options(PlaybackRequestOptions {
            has_gpu_accel: true,
            ..Default::default()
        });
    let s3 = mgr.create_session(&client, &version, p3_retry).unwrap();
    assert!(s3.is_transcoding());
    assert_eq!(mgr.active_transcode_count(), 2);
}

#[test]
fn test_session_manager_idle_pruning() {
    let config = SessionManagerConfig {
        max_concurrent_transcodes: 2,
        idle_timeout_secs: 30, // 30s timeout
        heartbeat_interval_secs: 10,
    };
    let mgr = StreamingSessionManager::new(config);
    let client = ClientDeviceProfile::desktop_mpv();
    let version = make_test_version(
        "test.mp4",
        "h264",
        ResolutionLabel::Res1080p,
        HdrFormat::Sdr,
        3000,
        AudioCodec::Aac,
        AudioChannels::Stereo,
        None,
    );

    let p = CreateSessionParams::new("m1", "p1", "d1", 500);
    let session = mgr.create_session(&client, &version, p).unwrap();
    assert_eq!(mgr.active_session_count(), 1);

    // At t + 20s, session should NOT be pruned
    let pruned_early = mgr
        .prune_idle_sessions(session.last_heartbeat_secs + 20)
        .unwrap();
    assert!(pruned_early.is_empty());
    assert_eq!(mgr.active_session_count(), 1);

    // At t + 35s (> 30s timeout), session should be pruned
    let pruned_late = mgr
        .prune_idle_sessions(session.last_heartbeat_secs + 35)
        .unwrap();
    assert_eq!(pruned_late.len(), 1);
    assert_eq!(pruned_late[0].session_id, session.session_id);
    assert_eq!(mgr.active_session_count(), 0);
}

#[test]
fn test_webcodecs_probed_chrome_direct_streams_hevc_and_av1_mkv_without_transcode() {
    let mut client = ClientDeviceProfile::web_chrome();
    // Simulate client WebCodecs / MediaCapabilities probe detecting HEVC & AV1 over CMAF fMP4
    client.supported_video_codecs.insert("hevc".into());
    client.supported_video_codecs.insert("av1".into());
    client.max_resolution = ResolutionLabel::Res2160p_4K;

    for codec in ["hevc", "av1"] {
        let ver = make_test_version(
            &format!("sample_{codec}.mkv"),
            codec,
            ResolutionLabel::Res2160p_4K,
            HdrFormat::Sdr,
            24_000,
            AudioCodec::Aac,
            AudioChannels::Stereo,
            None,
        );
        let decision = evaluate_playback_decision(
            &client,
            &ver,
            Some("mkv"),
            &PlaybackRequestOptions::default(),
        );
        assert!(
            matches!(decision, StreamingDecision::DirectStream { .. }),
            "Expected lossless DirectStream for {codec} MKV when WebCodecs reports support, got {decision:?}"
        );
    }
}
