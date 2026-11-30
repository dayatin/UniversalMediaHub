//! Integration and unit tests for local Whisper speech-to-text subtitle generation & WebVTT export
//! (`FR-AI-003`, `FR-MED-006`, `NFR-RES-001`, `NFR-RES-003`, `ADR-006`, `ADR-013`).

use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use umh_ai::engine::AiConfig;
use umh_ai::error::AiError;
use umh_ai::whisper::{
    format_vtt_timestamp, parse_vtt_timestamp, MockWhisperRunner, VttDocument, WhisperOptions,
    WhisperSubtitleGenerator,
};

#[test]
fn test_vtt_timestamp_formatting_and_parsing() {
    // Zero timestamp
    assert_eq!(format_vtt_timestamp(0.0), "00:00:00.000");
    assert!((parse_vtt_timestamp("00:00:00.000").unwrap() - 0.0).abs() < 1e-4);

    // Sub-minute timestamp: 1.5s
    assert_eq!(format_vtt_timestamp(1.5), "00:00:01.500");
    assert!((parse_vtt_timestamp("00:00:01.500").unwrap() - 1.5).abs() < 1e-4);

    // Multi-minute timestamp: 83.456s (1m 23s 456ms)
    assert_eq!(format_vtt_timestamp(83.456), "00:01:23.456");
    assert!((parse_vtt_timestamp("00:01:23.456").unwrap() - 83.456).abs() < 1e-3);
    assert!((parse_vtt_timestamp("01:23.456").unwrap() - 83.456).abs() < 1e-3);

    // Multi-hour timestamp: 3665.123s (1h 1m 5s 123ms)
    assert_eq!(format_vtt_timestamp(3665.123), "01:01:05.123");
    assert!((parse_vtt_timestamp("01:01:05.123").unwrap() - 3665.123).abs() < 1e-3);

    // Malformed parsing
    assert!(parse_vtt_timestamp("invalid-timestamp").is_none());
    assert!(parse_vtt_timestamp("00:00:00:00:00").is_none());
}

#[test]
fn test_vtt_document_building_and_serialization() {
    let mut doc = VttDocument::new("en", "Apollo 13 (1995).mkv");
    doc.add_cue(1.0, 4.5, "Houston, we have a problem.", 0.98);
    doc.add_cue(5.0, 8.2, "This is Mission Control, say again.", 0.96);

    assert_eq!(doc.cues.len(), 2);
    assert_eq!(doc.cues[0].index, 1);
    assert_eq!(doc.cues[1].index, 2);

    let vtt_str = doc.to_vtt_string();
    assert!(vtt_str.starts_with("WEBVTT\n"));
    assert!(vtt_str.contains("NOTE Universal Media Hub AI Subtitles (lang: en)\n"));
    assert!(vtt_str.contains("1\n00:00:01.000 --> 00:00:04.500\nHouston, we have a problem.\n"));
    assert!(
        vtt_str.contains("2\n00:00:05.000 --> 00:00:08.200\nThis is Mission Control, say again.\n")
    );
}

#[test]
fn test_sidecar_path_derivation_fr_med_006() {
    let media_path = Path::new("C:/media/movies/Apollo 13 (1995).mkv");
    let sidecar_en = VttDocument::sidecar_path(media_path, "en");
    assert_eq!(
        sidecar_en,
        Path::new("C:/media/movies/Apollo 13 (1995).en.ai.vtt")
    );

    let posix_media = Path::new("/var/media/tv/Breaking Bad S01E01.mp4");
    let sidecar_es = VttDocument::sidecar_path(posix_media, "es");
    assert_eq!(
        sidecar_es,
        Path::new("/var/media/tv/Breaking Bad S01E01.es.ai.vtt")
    );
}

#[tokio::test]
async fn test_whisper_generator_disabled_by_default_fr_ai_001() {
    let default_config = AiConfig::default();
    assert!(!default_config.enabled);

    let generator = WhisperSubtitleGenerator::new(default_config);
    let options = WhisperOptions::default();
    let samples = vec![0.0f32; 16000];

    let result = generator
        .generate_subtitles(&samples, "test_movie.mkv", &options)
        .await;

    match result {
        Err(AiError::AiDisabled) => {}
        other => panic!("Expected AiError::AiDisabled, got {:?}", other),
    }
}

#[tokio::test]
async fn test_whisper_generator_preemptive_playback_yielding_nfr_res_003() {
    let config = AiConfig::local_only("./test_models");
    let runner = Arc::new(MockWhisperRunner::realistic_dialogue());
    let playback_active = Arc::new(AtomicBool::new(true)); // Active playback

    let generator = WhisperSubtitleGenerator::with_runner(config, runner, playback_active.clone());
    let options = WhisperOptions::default();
    let samples = vec![0.0f32; 16000];

    // Inference must be preempted
    let result = generator
        .generate_subtitles(&samples, "movie.mp4", &options)
        .await;
    match result {
        Err(AiError::PreemptedByPlayback) => {}
        other => panic!("Expected PreemptedByPlayback, got {:?}", other),
    }

    // Playback finishes -> inference succeeds
    playback_active.store(false, std::sync::atomic::Ordering::SeqCst);
    let success = generator
        .generate_subtitles(&samples, "movie.mp4", &options)
        .await;
    assert!(success.is_ok());
    assert_eq!(success.unwrap().cues.len(), 3);
}

#[tokio::test]
async fn test_whisper_generator_mock_runner_transcription() {
    let config = AiConfig::local_only("./test_models");
    let runner = Arc::new(MockWhisperRunner::realistic_dialogue());
    let playback_active = Arc::new(AtomicBool::new(false));

    let generator = WhisperSubtitleGenerator::with_runner(config, runner, playback_active);
    let options = WhisperOptions::default();
    let samples = vec![0.0f32; 32000]; // 2 seconds of 16kHz audio

    let doc = generator
        .generate_subtitles(&samples, "apollo13.mkv", &options)
        .await
        .expect("Transcription should succeed");

    assert_eq!(doc.language, "en");
    assert_eq!(doc.source_media, "apollo13.mkv");
    assert_eq!(doc.cues.len(), 3);
    assert_eq!(doc.cues[0].text, "Houston, we have a problem.");
    assert_eq!(doc.cues[1].text, "This is Mission Control, say again.");
    assert_eq!(
        doc.cues[2].text,
        "Main B bus undervolt detected on instrument panel."
    );
}

#[tokio::test]
async fn test_whisper_generator_export_sidecar_file() {
    let temp_dir = std::env::temp_dir().join(format!("umh_whisper_test_{}", std::process::id()));
    tokio::fs::create_dir_all(&temp_dir).await.unwrap();

    let media_path = temp_dir.join("Interstellar (2014).mkv");
    // Touch media file
    tokio::fs::write(&media_path, b"dummy media bytes")
        .await
        .unwrap();

    let config = AiConfig::local_only("./test_models");
    let runner = Arc::new(MockWhisperRunner::realistic_dialogue());
    let playback_active = Arc::new(AtomicBool::new(false));

    let generator = WhisperSubtitleGenerator::with_runner(config, runner, playback_active);
    let options = WhisperOptions {
        language: Some("en".into()),
        ..Default::default()
    };
    let samples = vec![0.0f32; 16000];

    let sidecar_path = generator
        .generate_and_export_sidecar(&media_path, &samples, &options)
        .await
        .expect("Sidecar export should succeed");

    assert_eq!(sidecar_path, temp_dir.join("Interstellar (2014).en.ai.vtt"));
    assert!(sidecar_path.exists());

    let content = tokio::fs::read_to_string(&sidecar_path).await.unwrap();
    assert!(content.starts_with("WEBVTT\n"));
    assert!(content.contains("Houston, we have a problem."));

    // Cleanup
    let _ = tokio::fs::remove_dir_all(&temp_dir).await;
}

#[tokio::test]
async fn test_whisper_generator_failure_injection() {
    let config = AiConfig::local_only("./test_models");
    let runner = Arc::new(MockWhisperRunner::failing());
    let playback_active = Arc::new(AtomicBool::new(false));

    let generator = WhisperSubtitleGenerator::with_runner(config, runner, playback_active);
    let options = WhisperOptions::default();
    let samples = vec![0.0f32; 16000];

    let result = generator
        .generate_subtitles(&samples, "bad_file.mkv", &options)
        .await;

    match result {
        Err(AiError::InferenceFailed { reason }) => {
            assert!(reason.contains("Simulated Whisper model failure"));
        }
        other => panic!("Expected InferenceFailed, got {:?}", other),
    }
}
