//! Integration and unit tests for intro/credits marker detection and vision scene classification (`FR-ADV-002`, `FR-AI-003`, `NFR-RES-001`, `NFR-RES-003`).

use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use umh_ai::engine::{AiConfig, AiProviderType};
use umh_ai::error::AiError;
use umh_ai::markers::{
    AudioFingerprint, BlackFrameTransition, MarkerDetector, MarkerInterval, MarkerType,
    SeasonEpisodeFingerprint, SilenceInterval,
};
use umh_ai::vision::{cluster_photos, NsfwFlag, SceneCategory, VisionClassifier, VisualEmbedding};

#[test]
fn test_marker_interval_validation_and_methods() {
    // Valid interval
    let marker = MarkerInterval::new(MarkerType::Intro, 15.0, 95.0, 0.92).unwrap();
    assert_eq!(marker.marker_type, MarkerType::Intro);
    assert_eq!(marker.marker_type.as_str(), "Intro");
    assert_eq!(marker.start_secs, 15.0);
    assert_eq!(marker.end_secs, 95.0);
    assert_eq!(marker.duration(), 80.0);
    assert_eq!(marker.confidence, 0.92);

    assert!(marker.contains(15.0));
    assert!(marker.contains(50.0));
    assert!(marker.contains(95.0));
    assert!(!marker.contains(10.0));
    assert!(!marker.contains(100.0));

    // Invalid negative start
    let err_neg = MarkerInterval::new(MarkerType::Intro, -5.0, 30.0, 0.90);
    assert!(matches!(err_neg, Err(AiError::InvalidModelInput(_))));

    // Invalid end <= start
    let err_end = MarkerInterval::new(MarkerType::Credits, 50.0, 40.0, 0.90);
    assert!(matches!(err_end, Err(AiError::InvalidModelInput(_))));

    // Confidence clamped
    let clamped_high = MarkerInterval::new(MarkerType::Recap, 0.0, 30.0, 1.8).unwrap();
    assert_eq!(clamped_high.confidence, 1.0);
    let clamped_low = MarkerInterval::new(MarkerType::Commercial, 0.0, 30.0, -0.5).unwrap();
    assert_eq!(clamped_low.confidence, 0.0);
}

#[test]
fn test_marker_detector_disabled_by_default_fr_ai_001() {
    let config = AiConfig::default(); // enabled: false
    let playback_active = Arc::new(AtomicBool::new(false));
    let detector = MarkerDetector::new(config, playback_active).unwrap();

    let res = detector.detect_single_episode(None, 1200.0, &[], &[]);
    assert!(matches!(res, Err(AiError::AiDisabled)));
}

#[test]
fn test_marker_detector_preemptive_playback_yielding_nfr_res_003() {
    let config = AiConfig {
        enabled: true,
        provider_type: AiProviderType::LocalEmbedded,
        yield_to_playback: true,
        ..Default::default()
    };
    let playback_active = Arc::new(AtomicBool::new(true)); // Active playback
    let detector = MarkerDetector::new(config, playback_active).unwrap();

    let res = detector.detect_single_episode(None, 1200.0, &[], &[]);
    assert!(matches!(res, Err(AiError::PreemptedByPlayback)));
}

#[test]
fn test_single_episode_marker_detection_with_black_frames_and_silence() {
    let config = AiConfig {
        enabled: true,
        provider_type: AiProviderType::LocalEmbedded,
        ..Default::default()
    };
    let playback_active = Arc::new(AtomicBool::new(false));
    let detector = MarkerDetector::new(config, playback_active).unwrap();

    let duration = 1400.0;
    let black_frames = vec![
        BlackFrameTransition {
            start_secs: 14.5,
            end_secs: 15.0,
            average_luminance: 0.01,
        },
        BlackFrameTransition {
            start_secs: 95.0,
            end_secs: 95.5,
            average_luminance: 0.01,
        },
        BlackFrameTransition {
            start_secs: 1320.0,
            end_secs: 1321.0,
            average_luminance: 0.01,
        },
    ];

    let silences = vec![
        SilenceInterval {
            start_secs: 14.8,
            end_secs: 15.2,
            volume_db: -58.0,
        },
        SilenceInterval {
            start_secs: 94.8,
            end_secs: 95.2,
            volume_db: -60.0,
        },
    ];

    let result = detector
        .detect_single_episode(None, duration, &black_frames, &silences)
        .unwrap();

    assert_eq!(result.duration_secs, 1400.0);
    assert!(result.intro().is_some());
    let intro = result.intro().unwrap();
    assert_eq!(intro.marker_type, MarkerType::Intro);
    assert_eq!(intro.start_secs, 15.0);
    assert_eq!(intro.end_secs, 95.0);
    assert!(intro.confidence >= 0.90);

    assert!(result.credits().is_some());
    let credits = result.credits().unwrap();
    assert_eq!(credits.marker_type, MarkerType::Credits);
    assert_eq!(credits.start_secs, 1320.0);
    assert_eq!(credits.end_secs, 1400.0);

    // Convert to core MediaMarkers
    let mm = result.to_media_markers();
    assert_eq!(mm.intro_start_secs, Some(15.0));
    assert_eq!(mm.intro_end_secs, Some(95.0));
    assert_eq!(mm.credits_start_secs, Some(1320.0));
    assert!(mm.confidence >= 0.90);
}

#[test]
fn test_cross_season_fingerprint_correlation_fr_adv_002() {
    let config = AiConfig {
        enabled: true,
        provider_type: AiProviderType::LocalEmbedded,
        ..Default::default()
    };
    let playback_active = Arc::new(AtomicBool::new(false));
    let detector = MarkerDetector::new(config, playback_active).unwrap();

    // Create synthetic audio for episode 1 and episode 2
    // Both share a repeating 45s theme song between 30s and 75s
    let sample_rate = 16000;
    let total_secs = 600.0; // 10 minutes
    let total_samples = (total_secs * sample_rate as f64) as usize;

    let mut samples1 = vec![0.0f32; total_samples];
    let mut samples2 = vec![0.0f32; total_samples];

    // Theme song at 30s..75s (frequency 440 Hz tone)
    let theme_start = 30 * sample_rate;
    let theme_end = 75 * sample_rate;
    for i in theme_start..theme_end {
        let t = i as f32 / sample_rate as f32;
        let val = (t * 440.0 * 2.0 * std::f32::consts::PI).sin();
        samples1[i] = val;
        samples2[i] = val;
    }

    // Different dialogue elsewhere (e.g. 200 Hz vs 300 Hz before theme, 500 Hz vs 600 Hz after theme)
    for i in 0..theme_start {
        let t = i as f32 / sample_rate as f32;
        samples1[i] = (t * 200.0 * 2.0 * std::f32::consts::PI).sin();
        samples2[i] = (t * 300.0 * 2.0 * std::f32::consts::PI).sin();
    }
    for i in theme_end..total_samples {
        let t = i as f32 / sample_rate as f32;
        samples1[i] = (t * 500.0 * 2.0 * std::f32::consts::PI).sin();
        samples2[i] = (t * 600.0 * 2.0 * std::f32::consts::PI).sin();
    }

    let fp1 = AudioFingerprint::from_pcm_samples(&samples1, sample_rate as u32, 1.0);
    let fp2 = AudioFingerprint::from_pcm_samples(&samples2, sample_rate as u32, 1.0);

    let ep1 = SeasonEpisodeFingerprint {
        episode_id: "Show.S01E01.mkv".to_string(),
        duration_secs: total_secs,
        fingerprint: fp1,
    };
    let ep2 = SeasonEpisodeFingerprint {
        episode_id: "Show.S01E02.mkv".to_string(),
        duration_secs: total_secs,
        fingerprint: fp2,
    };

    let season_results = detector.detect_cross_season(&[ep1, ep2]).unwrap();
    assert_eq!(season_results.len(), 2);

    for res in &season_results {
        assert!(res.intro().is_some());
        let intro = res.intro().unwrap();
        assert_eq!(intro.marker_type, MarkerType::Intro);
        // Intro should start around 30s and span roughly 45s
        assert!((intro.start_secs - 30.0).abs() <= 5.0);
        assert!((intro.end_secs - 75.0).abs() <= 5.0);
        assert!(intro.confidence >= 0.85);

        assert!(res.credits().is_some());
    }
}

#[test]
fn test_vision_classifier_disabled_and_playback_preemption() {
    let disabled_cfg = AiConfig::default();
    let playback_active = Arc::new(AtomicBool::new(false));
    let classifier = VisionClassifier::new(disabled_cfg, playback_active.clone()).unwrap();

    let dummy_pixels = vec![128u8; 100 * 100 * 3];
    let err = classifier.analyze_rgb(&dummy_pixels, 100, 100);
    assert!(matches!(err, Err(AiError::AiDisabled)));

    let enabled_cfg = AiConfig {
        enabled: true,
        provider_type: AiProviderType::LocalEmbedded,
        ..Default::default()
    };
    playback_active.store(true, std::sync::atomic::Ordering::SeqCst);
    let active_classifier = VisionClassifier::new(enabled_cfg, playback_active).unwrap();
    let preempt_err = active_classifier.analyze_rgb(&dummy_pixels, 100, 100);
    assert!(matches!(preempt_err, Err(AiError::PreemptedByPlayback)));
}

#[test]
fn test_vision_scene_classification_landscape_sky() {
    let config = AiConfig {
        enabled: true,
        provider_type: AiProviderType::LocalEmbedded,
        ..Default::default()
    };
    let playback_active = Arc::new(AtomicBool::new(false));
    let classifier = VisionClassifier::new(config, playback_active).unwrap();

    // 200x100 image (landscape, width > height) with sky blue color (R: 100, G: 160, B: 240)
    let width = 200;
    let height = 100;
    let mut pixels = Vec::with_capacity((width * height * 3) as usize);
    for _ in 0..(width * height) {
        pixels.push(100); // R
        pixels.push(160); // G
        pixels.push(240); // B
    }

    let result = classifier.analyze_rgb(&pixels, width, height).unwrap();
    assert_eq!(result.width, 200);
    assert_eq!(result.height, 100);
    assert!(result.is_landscape);
    assert!(!result.is_portrait);
    assert_eq!(result.aspect_ratio, 2.0);

    // Tags should include landscape and sky
    let tag_labels: Vec<&str> = result.tags.iter().map(|t| t.label.as_str()).collect();
    assert!(tag_labels.contains(&"landscape"));
    assert!(tag_labels.contains(&"sky"));

    // Dominant color should be blue/cyan
    assert!(!result.dominant_colors.is_empty());

    // NSFW safe rating
    assert!(result.nsfw.is_safe());
    assert_eq!(result.nsfw.flag, NsfwFlag::Safe);

    // Check embedding dimensions
    assert_eq!(result.embedding.vector.len(), 384);
}

#[test]
fn test_vision_scene_classification_portrait_nature() {
    let config = AiConfig {
        enabled: true,
        provider_type: AiProviderType::LocalEmbedded,
        ..Default::default()
    };
    let playback_active = Arc::new(AtomicBool::new(false));
    let classifier = VisionClassifier::new(config, playback_active).unwrap();

    // 100x200 image (portrait, height > width) with forest green color (R: 40, G: 180, B: 50)
    let width = 100;
    let height = 200;
    let mut pixels = Vec::with_capacity((width * height * 3) as usize);
    for _ in 0..(width * height) {
        pixels.push(40); // R
        pixels.push(180); // G
        pixels.push(50); // B
    }

    let result = classifier.analyze_rgb(&pixels, width, height).unwrap();
    assert!(result.is_portrait);
    assert!(!result.is_landscape);
    assert_eq!(result.aspect_ratio, 0.5);

    let tag_labels: Vec<&str> = result.tags.iter().map(|t| t.label.as_str()).collect();
    assert!(tag_labels.contains(&"portrait"));
    assert!(tag_labels.contains(&"nature"));

    let nature_tag = result.tags.iter().find(|t| t.label == "nature").unwrap();
    assert_eq!(nature_tag.category, SceneCategory::Nature);

    // Conversion to ImageClassification
    let ic = result.to_image_classification();
    assert_eq!(
        ic.labels,
        result
            .tags
            .iter()
            .map(|t| t.label.clone())
            .collect::<Vec<_>>()
    );
    assert_eq!(ic.embedding.len(), 384);
}

#[test]
fn test_visual_embedding_cosine_similarity() {
    let mut v1 = vec![0.0f32; 384];
    let mut v2 = vec![0.0f32; 384];

    for i in 0..384 {
        v1[i] = (i as f32).sin();
        v2[i] = (i as f32).sin();
    }

    let emb1 = VisualEmbedding::from_raw_vector(v1).unwrap();
    let emb2 = VisualEmbedding::from_raw_vector(v2).unwrap();

    let sim = emb1.cosine_similarity(&emb2);
    assert!(
        (sim - 1.0).abs() < 1e-4,
        "Identical vectors must have cosine similarity ~1.0"
    );

    // Invalid dimension check
    let invalid_len = VisualEmbedding::from_raw_vector(vec![1.0; 128]);
    assert!(matches!(
        invalid_len,
        Err(AiError::InvalidEmbeddingDimension {
            expected: 384,
            actual: 128
        })
    ));
}

#[test]
fn test_photo_clustering_by_embedding() {
    let config = AiConfig {
        enabled: true,
        provider_type: AiProviderType::LocalEmbedded,
        ..Default::default()
    };
    let playback_active = Arc::new(AtomicBool::new(false));
    let classifier = VisionClassifier::new(config, playback_active).unwrap();

    // Scene A: Sky Blue (2 images: 200x200 with minor variance)
    let mut sky1 = vec![0u8; 200 * 200 * 3];
    let mut sky2 = vec![0u8; 200 * 200 * 3];
    for chunk in sky1.chunks_exact_mut(3) {
        chunk[0] = 100;
        chunk[1] = 160;
        chunk[2] = 240;
    }
    for chunk in sky2.chunks_exact_mut(3) {
        chunk[0] = 102;
        chunk[1] = 162;
        chunk[2] = 238;
    }

    // Scene B: Forest Green (2 images: 200x200 with minor variance)
    let mut green1 = vec![0u8; 200 * 200 * 3];
    let mut green2 = vec![0u8; 200 * 200 * 3];
    for chunk in green1.chunks_exact_mut(3) {
        chunk[0] = 40;
        chunk[1] = 180;
        chunk[2] = 50;
    }
    for chunk in green2.chunks_exact_mut(3) {
        chunk[0] = 42;
        chunk[1] = 178;
        chunk[2] = 52;
    }

    let a1 = classifier.analyze_rgb(&sky1, 200, 200).unwrap();
    let a2 = classifier.analyze_rgb(&sky2, 200, 200).unwrap();
    let b1 = classifier.analyze_rgb(&green1, 200, 200).unwrap();
    let b2 = classifier.analyze_rgb(&green2, 200, 200).unwrap();

    let photos = vec![a1, a2, b1, b2];
    let clusters = cluster_photos(&photos, 0.95);

    assert_eq!(
        clusters.len(),
        2,
        "Expected 2 distinct clusters for sky vs green"
    );
    assert_eq!(
        clusters[0],
        vec![0, 1],
        "Cluster 0 should contain photos 0 and 1"
    );
    assert_eq!(
        clusters[1],
        vec![2, 3],
        "Cluster 1 should contain photos 2 and 3"
    );
}
