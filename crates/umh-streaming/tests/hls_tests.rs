//! Integration tests for Adaptive Bitrate (ABR) ladder, HLS segmenter, and transcode scratch manager (`FR-STM-002`, `FR-STM-003`, `NFR-RES-004`).

#![forbid(unsafe_code)]

use std::path::PathBuf;
use umh_media::taxonomy::{HdrFormat, ResolutionLabel};
use umh_streaming::{
    build_hls_direct_stream_cmaf_args, build_hls_transcode_args, generate_cmaf_media_playlist,
    generate_master_playlist, generate_media_playlist, AbrLadder, AbrTier,
    HlsDirectStreamCmafOptions, HlsSegment, HlsStreamSession, HlsTranscodeOptions, ScratchConfig,
    ScratchManager, ToneMappingAlgorithm, DEFAULT_CMAF_INIT_FILENAME,
    DEFAULT_HLS_SEGMENT_DURATION_SECS, DEFAULT_MAX_TOTAL_SCRATCH_BYTES,
};

#[test]
fn test_abr_ladder_source_capped_never_upscales() {
    // 720p source media: must NOT generate 1080p tier
    let ladder = AbrLadder::generate(ResolutionLabel::Res720p, 4500, None);

    assert_eq!(ladder.tier_count(), 3);
    assert_eq!(ladder.tiers[0].name, "720p");
    assert_eq!(ladder.tiers[1].name, "480p");
    assert_eq!(ladder.tiers[2].name, "360p");

    for tier in &ladder.tiers {
        assert!(
            tier.resolution.quality_rank() <= ResolutionLabel::Res720p.quality_rank(),
            "Tier resolution must not exceed source resolution"
        );
    }
}

#[test]
fn test_abr_ladder_source_bitrate_capping() {
    // 1080p source at low bitrate (2000 kbps): top tier must be capped to source bitrate
    let ladder = AbrLadder::generate(ResolutionLabel::Res1080p, 2000, None);

    let top = ladder.top_tier().expect("Top tier must exist");
    assert_eq!(top.name, "1080p");
    assert!(
        top.video_bitrate_kbps <= 2000,
        "Tier video bitrate ({}) must not exceed source bitrate (2000)",
        top.video_bitrate_kbps
    );
}

#[test]
fn test_abr_ladder_wan_bandwidth_filtering() {
    // 1080p source with 2500 kbps WAN client limit
    let ladder = AbrLadder::generate(ResolutionLabel::Res1080p, 10000, Some(2500));

    for tier in &ladder.tiers {
        let total_kbps = tier.video_bitrate_kbps + tier.audio_bitrate_kbps;
        assert!(
            total_kbps <= 2500,
            "Tier total bitrate ({}) must fit within bandwidth limit (2500)",
            total_kbps
        );
    }
    // Top tier should be 480p (1500+128 = 1628 kbps < 2500 kbps)
    assert_eq!(ladder.tiers[0].name, "480p");
}

#[test]
fn test_generate_master_playlist_rfc_8216_compliance() {
    let ladder = AbrLadder::generate(ResolutionLabel::Res1080p, 8000, None);
    let playlist = generate_master_playlist(&ladder, "hls_stream");

    assert!(playlist.starts_with("#EXTM3U\n"));
    assert!(playlist.contains("#EXT-X-VERSION:6"));
    assert!(playlist.contains("#EXT-X-INDEPENDENT-SEGMENTS"));
    assert!(playlist.contains("#EXT-X-STREAM-INF:BANDWIDTH="));
    assert!(playlist.contains("RESOLUTION=1920x1080"));
    assert!(playlist.contains("RESOLUTION=1280x720"));
    assert!(playlist.contains("CODECS=\"avc1.640028,mp4a.40.2\""));
    assert!(playlist.contains("hls_stream/stream_0/index.m3u8"));
}

#[test]
fn test_generate_media_playlist_live_and_complete() {
    let segments = vec![
        HlsSegment {
            sequence: 0,
            filename: "segment_000.m4s".into(),
            duration_secs: 4.000,
            size_bytes: 524288,
            timestamp_secs: 1732876000,
        },
        HlsSegment {
            sequence: 1,
            filename: "segment_001.m4s".into(),
            duration_secs: 4.000,
            size_bytes: 512000,
            timestamp_secs: 1732876004,
        },
    ];

    // Live event playlist (not finished)
    let live_playlist = generate_media_playlist(&segments, 4, false, 0);
    assert!(live_playlist.contains("#EXT-X-TARGETDURATION:4"));
    assert!(live_playlist.contains("#EXT-X-MEDIA-SEQUENCE:0"));
    assert!(live_playlist.contains("#EXTINF:4.000000,\nsegment_000.m4s"));
    assert!(live_playlist.contains("#EXTINF:4.000000,\nsegment_001.m4s"));
    assert!(!live_playlist.contains("#EXT-X-ENDLIST"));

    // Completed playlist
    let complete_playlist = generate_media_playlist(&segments, 4, true, 0);
    assert!(complete_playlist.ends_with("#EXT-X-ENDLIST\n"));
}

#[test]
fn test_hls_stream_session_segment_tracking() {
    let ladder = AbrLadder::generate(ResolutionLabel::Res1080p, 8000, None);
    let scratch_dir = std::env::temp_dir().join("umh_session_test_scratch");
    let mut session = HlsStreamSession::new("sess_abc123", ladder, scratch_dir);

    assert_eq!(session.total_segment_count(), 0);
    assert!(!session.is_complete);

    let seg0 = HlsSegment {
        sequence: 0,
        filename: "segment_000.m4s".into(),
        duration_secs: 4.0,
        size_bytes: 400000,
        timestamp_secs: 100,
    };
    session
        .add_segment(0, seg0)
        .expect("Adding segment to tier 0 should succeed");
    assert_eq!(session.total_segment_count(), 1);

    let variant_m3u8 = session
        .get_variant_playlist(0)
        .expect("Variant playlist retrieval");
    assert!(variant_m3u8.contains("segment_000.m4s"));

    session.mark_complete();
    assert!(session.is_complete);
    let finished_m3u8 = session.get_variant_playlist(0).unwrap();
    assert!(finished_m3u8.contains("#EXT-X-ENDLIST"));
}

#[test]
fn test_build_hls_transcode_args_keyframe_alignment_and_fmp4() {
    let tier = AbrTier {
        name: "720p".into(),
        resolution: ResolutionLabel::Res720p,
        width: 1280,
        height: 720,
        video_bitrate_kbps: 3500,
        audio_bitrate_kbps: 160,
        segment_duration_secs: DEFAULT_HLS_SEGMENT_DURATION_SECS,
        codecs: "avc1.4d401f,mp4a.40.2".into(),
    };

    let options = HlsTranscodeOptions::new(
        PathBuf::from("/media/video.mkv"),
        "sess_hls_01",
        tier,
        0,
        PathBuf::from("/scratch/sess_hls_01"),
    )
    .with_start_offset(60.0)
    .with_duration(120.0);

    let args = build_hls_transcode_args(&options).expect("HLS args build should succeed");
    let args_str: Vec<String> = args
        .iter()
        .map(|a| a.to_string_lossy().to_string())
        .collect();

    // Fast seek before -i
    let ss_idx = args_str
        .iter()
        .position(|r| r == "-ss")
        .expect("-ss present");
    let i_idx = args_str.iter().position(|r| r == "-i").expect("-i present");
    assert!(ss_idx < i_idx);
    assert_eq!(args_str[ss_idx + 1], "60.000");

    // Scale filter
    let vf_idx = args_str
        .iter()
        .position(|r| r == "-vf")
        .expect("-vf present");
    assert!(args_str[vf_idx + 1].contains("scale=w=1280:h=720"));

    // Keyframe alignment (FR-STM-003: 4-second boundaries)
    let kf_idx = args_str
        .iter()
        .position(|r| r == "-force_key_frames")
        .expect("-force_key_frames present");
    assert_eq!(args_str[kf_idx + 1], "expr:gte(t,n_forced*4)");

    // HLS segmenting flags
    let f_idx = args_str.iter().position(|r| r == "-f").expect("-f present");
    assert_eq!(args_str[f_idx + 1], "hls");

    let ht_idx = args_str
        .iter()
        .position(|r| r == "-hls_time")
        .expect("-hls_time present");
    assert_eq!(args_str[ht_idx + 1], "4");

    let st_idx = args_str
        .iter()
        .position(|r| r == "-hls_segment_type")
        .expect("-hls_segment_type present");
    assert_eq!(args_str[st_idx + 1], "fmp4");
}

#[test]
fn test_build_hls_transcode_args_hardware_accel() {
    let tier = AbrTier {
        name: "1080p".into(),
        resolution: ResolutionLabel::Res1080p,
        width: 1920,
        height: 1080,
        video_bitrate_kbps: 8000,
        audio_bitrate_kbps: 192,
        segment_duration_secs: DEFAULT_HLS_SEGMENT_DURATION_SECS,
        codecs: "avc1.640028,mp4a.40.2".into(),
    };

    let options = HlsTranscodeOptions::new(
        PathBuf::from("/media/video.mkv"),
        "sess_qsv",
        tier,
        0,
        PathBuf::from("/scratch/sess_qsv"),
    )
    .with_hw_accel("qsv");

    let args = build_hls_transcode_args(&options).expect("QSV args build should succeed");
    let args_str: Vec<String> = args
        .iter()
        .map(|a| a.to_string_lossy().to_string())
        .collect();

    let cv_idx = args_str
        .iter()
        .position(|r| r == "-c:v")
        .expect("-c:v present");
    assert_eq!(args_str[cv_idx + 1], "h264_qsv");
}

#[test]
fn test_scratch_manager_crud_and_quota_enforcement_nfr_res_004() {
    let test_root =
        std::env::temp_dir().join(format!("umh_scratch_quota_test_{}", rand::random::<u64>()));
    let config = ScratchConfig {
        scratch_root: test_root.clone(),
        max_total_scratch_bytes: 10 * 1024 * 1024, // 10 MB limit for test
        max_session_scratch_bytes: 5 * 1024 * 1024,
    };
    let mgr = ScratchManager::new(config);

    let session_id = "sess_user_01";
    let session_dir = mgr
        .create_session_scratch(session_id)
        .expect("Session scratch creation should succeed");
    assert!(session_dir.exists());

    // Write a dummy 1 MB file
    let dummy_file = session_dir.join("segment_000.m4s");
    std::fs::write(&dummy_file, vec![0u8; 1024 * 1024]).expect("Write 1MB dummy");

    let session_usage = mgr.measure_session_usage_bytes(session_id).unwrap();
    assert_eq!(session_usage, 1024 * 1024);

    let total_usage = mgr.measure_total_usage_bytes().unwrap();
    assert_eq!(total_usage, 1024 * 1024);

    // Check available quota: 5 MB should fit
    assert!(mgr.check_quota_available(5 * 1024 * 1024).unwrap());
    // 15 MB should exceed 10 MB quota
    assert!(!mgr.check_quota_available(15 * 1024 * 1024).unwrap());

    // Clean session scratch
    mgr.clean_session_scratch(session_id).unwrap();
    assert!(!session_dir.exists());

    let _ = std::fs::remove_dir_all(&test_root);
}

#[test]
fn test_scratch_manager_purge_orphaned_sessions() {
    let test_root =
        std::env::temp_dir().join(format!("umh_scratch_orphan_test_{}", rand::random::<u64>()));
    let config = ScratchConfig {
        scratch_root: test_root.clone(),
        max_total_scratch_bytes: DEFAULT_MAX_TOTAL_SCRATCH_BYTES,
        max_session_scratch_bytes: 1024 * 1024 * 1024,
    };
    let mgr = ScratchManager::new(config);

    // Create 3 session scratch directories
    let dir1 = mgr.create_session_scratch("sess_active_01").unwrap();
    let dir2 = mgr.create_session_scratch("sess_dead_02").unwrap();
    let dir3 = mgr.create_session_scratch("sess_dead_03").unwrap();

    assert!(dir1.exists());
    assert!(dir2.exists());
    assert!(dir3.exists());

    // Only sess_active_01 is active; dead_02 and dead_03 are orphaned
    let active = vec!["sess_active_01".to_string()];
    let purged = mgr.purge_orphaned_sessions(&active).unwrap();

    assert_eq!(purged, 2);
    assert!(dir1.exists());
    assert!(!dir2.exists());
    assert!(!dir3.exists());

    let _ = std::fs::remove_dir_all(&test_root);
}

#[test]
fn test_scratch_manager_sliding_window_eviction() {
    let test_root =
        std::env::temp_dir().join(format!("umh_scratch_window_test_{}", rand::random::<u64>()));
    let config = ScratchConfig {
        scratch_root: test_root.clone(),
        max_total_scratch_bytes: DEFAULT_MAX_TOTAL_SCRATCH_BYTES,
        max_session_scratch_bytes: 1024 * 1024 * 1024,
    };
    let mgr = ScratchManager::new(config);

    let session_id = "sess_window_01";
    let session_dir = mgr.create_session_scratch(session_id).unwrap();

    // Create 5 fake segment files
    for i in 0..5 {
        let seg_path = session_dir.join(format!("segment_{i:03}.m4s"));
        std::fs::write(&seg_path, b"test_segment_data").unwrap();
    }

    // Keep at most 3 segments; 2 oldest must be evicted
    let evicted = mgr.evict_oldest_segments(session_id, 3).unwrap();
    assert_eq!(evicted, 2);

    let remaining_count = std::fs::read_dir(&session_dir).unwrap().count();
    assert_eq!(remaining_count, 3);

    let _ = std::fs::remove_dir_all(&test_root);
}

#[test]
fn test_cmaf_fmp4_playlist_headers_and_direct_stream_hevc_av1_args() {
    let segments = vec![HlsSegment {
        sequence: 0,
        filename: "segment_000.m4s".into(),
        duration_secs: 4.0,
        size_bytes: 1024,
        timestamp_secs: 1732876000,
    }];
    let cmaf_pl =
        generate_cmaf_media_playlist(&segments, 4, false, 0, Some(DEFAULT_CMAF_INIT_FILENAME));
    assert!(cmaf_pl.contains("#EXT-X-VERSION:7"));
    assert!(cmaf_pl.contains("#EXT-X-INDEPENDENT-SEGMENTS"));
    assert!(cmaf_pl.contains("#EXT-X-MAP:URI=\"init.mp4\""));
    assert!(cmaf_pl.contains("segment_000.m4s"));

    // HEVC MKV -> lossless CMAF fMP4 DirectStream with -tag:v hvc1
    let hevc_opts = HlsDirectStreamCmafOptions::new(
        PathBuf::from("/media/hevc_4k.mkv"),
        "sess_cmaf_hevc",
        "hevc",
        PathBuf::from("/scratch/sess_cmaf_hevc"),
    );
    let hevc_args: Vec<String> = build_hls_direct_stream_cmaf_args(&hevc_opts)
        .expect("hevc cmaf args")
        .into_iter()
        .map(|s| s.to_string_lossy().into_owned())
        .collect();
    assert!(hevc_args.windows(2).any(|w| w == ["-c:v", "copy"]));
    assert!(hevc_args.windows(2).any(|w| w == ["-tag:v", "hvc1"]));
    assert!(hevc_args
        .windows(2)
        .any(|w| w == ["-hls_segment_type", "fmp4"]));
    assert!(hevc_args
        .windows(2)
        .any(|w| w == ["-hls_fmp4_init_filename", "init.mp4"]));
    assert!(hevc_args.iter().any(|a| a.ends_with("segment_%03d.m4s")));

    // AV1 MKV + incompatible audio -> lossless video copy + AAC transcode into CMAF fMP4
    let av1_opts = HlsDirectStreamCmafOptions::new(
        PathBuf::from("/media/av1_movie.mkv"),
        "sess_cmaf_av1",
        "av1",
        PathBuf::from("/scratch/sess_cmaf_av1"),
    )
    .with_audio_transcode(192);
    let av1_args: Vec<String> = build_hls_direct_stream_cmaf_args(&av1_opts)
        .expect("av1 cmaf args")
        .into_iter()
        .map(|s| s.to_string_lossy().into_owned())
        .collect();
    assert!(av1_args.windows(2).any(|w| w == ["-c:v", "copy"]));
    assert!(av1_args.windows(2).any(|w| w == ["-c:a", "aac"]));
    assert!(!av1_args.iter().any(|a| a == "hvc1"));
    assert!(av1_args
        .windows(2)
        .any(|w| w == ["-hls_segment_type", "fmp4"]));
}

#[test]
fn test_hls_hdr_to_sdr_tonemapping_and_vaapi_args() {
    let tier = AbrTier {
        name: "1080p".into(),
        resolution: ResolutionLabel::Res1080p,
        width: 1920,
        height: 1080,
        video_bitrate_kbps: 8000,
        audio_bitrate_kbps: 192,
        segment_duration_secs: DEFAULT_HLS_SEGMENT_DURATION_SECS,
        codecs: "avc1.640028,mp4a.40.2".into(),
    };
    let options = HlsTranscodeOptions::new(
        PathBuf::from("/media/dolby_vision.mkv"),
        "sess_hls_hdr",
        tier,
        0,
        PathBuf::from("/scratch/sess_hls_hdr"),
    )
    .with_hw_accel("vaapi")
    .with_hdr_to_sdr(HdrFormat::DolbyVision, ToneMappingAlgorithm::Hable);

    let args: Vec<String> = build_hls_transcode_args(&options)
        .expect("HLS HDR VA-API args build should succeed")
        .into_iter()
        .map(|s| s.to_string_lossy().into_owned())
        .collect();

    assert!(args.windows(2).any(|w| w == ["-hwaccel", "vaapi"]));
    assert!(args.contains(&"-vaapi_device".to_string()));
    assert!(args.windows(2).any(|w| w == ["-c:v", "h264_vaapi"]));
    assert!(args.windows(2).any(|w| w == ["-colorspace", "bt709"]));
    assert!(args.windows(2).any(|w| w == ["-color_trc", "bt709"]));
    let vf_idx = args.iter().position(|a| a == "-vf").expect("-vf missing");
    assert!(args[vf_idx + 1].contains("tonemap=hable:desat=0"));
    assert!(args[vf_idx + 1].contains("format=nv12,hwupload"));
}
