//! Integration tests for scan-time asynchronous WebVTT trickplay sprite sheet generation (`Subphase 4.2.2`).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock as TokioRwLock;
use umh_media::{
    build_trickplay_sprite_args, render_trickplay_sprite_vtt, DiscoveredCandidate, MediaCatalog,
    MediaDomain, MediaProbeConfig, MediaProber, MediaScanner, MockProbeRunner, MockTrickplayRunner,
    ScannerConfig, ScannerPhase, TrickplayConfig, TrickplayGenerator, TrickplayJobRequest,
};

const SAMPLE_MOVIE_PROBE: &str = r#"{
    "format": {
        "format_name": "matroska,webm",
        "duration": "125.0",
        "bit_rate": "8000000"
    },
    "streams": [
        {
            "index": 0,
            "codec_type": "video",
            "codec_name": "hevc",
            "width": 1920,
            "height": 1080
        }
    ]
}"#;

#[test]
fn test_trickplay_webvtt_sprite_rendering_and_ffmpeg_args() {
    let mut cfg = TrickplayConfig::with_output_dir(PathBuf::from("/cache/trickplay"));
    cfg.interval_secs = 10;
    cfg.tile_columns = 2;
    cfg.tile_rows = 2;
    cfg.tile_width = 160;
    cfg.tile_height = 90;

    // 45s at 10s interval => 5 cues => wraps onto sprite_001.jpg for 5th tile
    let (vtt, total_cues) = render_trickplay_sprite_vtt(45, &cfg, "");
    assert_eq!(total_cues, 5);
    assert!(vtt.starts_with("WEBVTT\n\n"));
    assert!(vtt.contains("00:00:00.000 --> 00:00:10.000\nsprite_000.jpg#xywh=0,0,160,90"));
    assert!(vtt.contains("00:00:10.000 --> 00:00:20.000\nsprite_000.jpg#xywh=160,0,160,90"));
    assert!(vtt.contains("00:00:30.000 --> 00:00:40.000\nsprite_000.jpg#xywh=160,90,160,90"));
    assert!(vtt.contains("00:00:40.000 --> 00:00:45.000\nsprite_001.jpg#xywh=0,0,160,90"));

    let args: Vec<String> = build_trickplay_sprite_args(
        &PathBuf::from("/media/movie.mkv"),
        &PathBuf::from("/cache/trickplay/mov_1/sprite_%03d.jpg"),
        &cfg,
    )
    .expect("args")
    .into_iter()
    .map(|a| a.to_string_lossy().into_owned())
    .collect();

    assert!(args.windows(2).any(|w| w == ["-skip_frame", "nokey"]));
    let vf_idx = args.iter().position(|a| a == "-vf").expect("-vf");
    assert!(args[vf_idx + 1].contains("fps=1/10"));
    assert!(args[vf_idx + 1].contains("tile=2x2"));
}

#[tokio::test]
async fn test_trickplay_generator_incremental_reuse() {
    let temp_dir = std::env::temp_dir().join(format!(
        "umh_trickplay_gen_{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos()
    ));
    let cfg = TrickplayConfig::with_output_dir(&temp_dir);
    let gen = TrickplayGenerator::with_runner(cfg, Arc::new(MockTrickplayRunner));

    let first = gen
        .generate(TrickplayJobRequest {
            media_id: "mov_test_1".into(),
            input_path: PathBuf::from("/media/sample.mkv"),
            duration_secs: 60,
        })
        .await
        .expect("first generation succeeds");
    assert!(!first.reused_cached);
    assert!(first.cues_vtt_path.exists());
    assert_eq!(first.sprite_paths.len(), 1);
    assert_eq!(first.total_cues, 6);

    let vtt_body = tokio::fs::read_to_string(&first.cues_vtt_path)
        .await
        .expect("vtt readable");
    assert!(vtt_body.contains("sprite_000.jpg#xywh=0,0,160,90"));

    // Second invocation reuses on-disk artifacts without re-invoking runner
    let second = gen
        .generate(TrickplayJobRequest {
            media_id: "mov_test_1".into(),
            input_path: PathBuf::from("/media/sample.mkv"),
            duration_secs: 60,
        })
        .await
        .expect("cached reuse succeeds");
    assert!(second.reused_cached);

    let _ = tokio::fs::remove_dir_all(&temp_dir).await;
}

#[tokio::test]
async fn test_media_scanner_queues_async_trickplay_sprites_during_scan() {
    let temp_dir = std::env::temp_dir().join(format!(
        "umh_trickplay_scan_{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos()
    ));

    let mut mock_prober = MockProbeRunner::new();
    mock_prober.register_response(
        "/media/Cinema.Movie.2025.mkv",
        SAMPLE_MOVIE_PROBE.as_bytes(),
    );
    mock_prober.register_response(
        "/media/Soundtrack.flac",
        br#"{"format":{"format_name":"flac","duration":"210.0"},"streams":[{"index":0,"codec_type":"audio","codec_name":"flac","channels":2}]}"#
            .as_slice(),
    );
    let prober = Arc::new(MediaProber::with_runner(
        MediaProbeConfig::default(),
        Arc::new(mock_prober),
    ));
    let catalog = Arc::new(TokioRwLock::new(MediaCatalog::new()));

    let scanner = MediaScanner::with_trickplay_runner(
        ScannerConfig {
            trickplay: Some(TrickplayConfig::with_output_dir(&temp_dir)),
            ..Default::default()
        },
        prober,
        catalog,
        Arc::new(MockTrickplayRunner),
    );

    let candidates = vec![
        DiscoveredCandidate {
            file_path: "/media/Cinema.Movie.2025.mkv".into(),
            file_id: "file-movie-tp".into(),
            size_bytes: 1_500_000_000,
            modified_timestamp: 1_700_000_100,
            domain: MediaDomain::Movie,
            file_extension: "mkv".into(),
        },
        DiscoveredCandidate {
            file_path: "/media/Soundtrack.flac".into(),
            file_id: "file-audio-skip".into(),
            size_bytes: 40_000_000,
            modified_timestamp: 1_700_000_100,
            domain: MediaDomain::Music,
            file_extension: "flac".into(),
        },
    ];

    let progress = scanner
        .scan_candidates(candidates, HashMap::new(), HashMap::new())
        .await
        .expect("scan succeeds");

    assert_eq!(progress.phase, ScannerPhase::Completed);
    assert_eq!(progress.total_probed, 2);
    // Only the video domain item should enqueue a trickplay job, never the FLAC music file
    assert_eq!(progress.trickplay_queued, 1);

    let tp_results = scanner.wait_trickplay_tasks().await;
    assert_eq!(tp_results.len(), 1);
    let tp = tp_results[0].as_ref().expect("trickplay succeeded");
    assert_eq!(tp.total_cues, 13); // 125s / 10s = 13 tiles
    assert!(tp.cues_vtt_path.exists());
    assert!(tp.sprite_paths[0].exists());

    let _ = tokio::fs::remove_dir_all(&temp_dir).await;
}
