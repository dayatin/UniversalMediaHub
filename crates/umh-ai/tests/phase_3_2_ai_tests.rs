//! Integration test suite for Phase 3.2: Local-First AI, Vector Indexing & Intelligent Media Discovery.

use umh_ai::face::{normalize_embedding, DetectedFace, FaceBoundingBox, FaceClusterEngine};
use umh_ai::governor::AiResourceGovernor;
use umh_ai::hardware::{ExecutionProvider, HardwareCapabilities};
use umh_ai::recommendations::{MediaItemProfile, RecommendationEngine, UserWatchRecord};
use umh_ai::AiError;
use umh_ai::{LocalEmbeddingRuntime, EMBEDDING_DIM};

#[test]
fn test_hardware_provider_detection_and_capabilities() {
    let caps = HardwareCapabilities::probe();

    assert!(caps.cpu_cores >= 1);
    assert!(caps.available_providers.contains(&ExecutionProvider::Cpu));

    #[cfg(target_os = "windows")]
    {
        assert!(caps
            .available_providers
            .contains(&ExecutionProvider::DirectMl));
        assert_eq!(caps.preferred_provider, ExecutionProvider::DirectMl);
        assert!(caps.estimated_vram_mb.is_some());
    }

    #[cfg(target_os = "macos")]
    {
        assert!(caps
            .available_providers
            .contains(&ExecutionProvider::CoreMl));
        assert_eq!(caps.preferred_provider, ExecutionProvider::CoreMl);
        assert!(caps.estimated_vram_mb.is_some());
    }

    assert_eq!(
        ExecutionProvider::Cpu.display_name(),
        "Host CPU (SIMD-accelerated)"
    );
    assert!(!ExecutionProvider::Cpu.is_hardware_accelerated());
    assert!(ExecutionProvider::DirectMl.is_hardware_accelerated());
}

#[test]
fn test_semantic_embedding_runtime_properties() {
    let runtime = LocalEmbeddingRuntime::new();

    let query = "Epic science fiction space travel wormhole black hole";
    let doc_relevant =
        "Interstellar directed by Christopher Nolan exploring deep space through a wormhole";
    let doc_irrelevant = "Gardening tips for growing organic tomatoes and bell peppers";

    let emb_q = runtime.encode_text(query);
    let emb_rel = runtime.encode_text(doc_relevant);
    let emb_irrel = runtime.encode_text(doc_irrelevant);

    assert_eq!(emb_q.vector.len(), EMBEDDING_DIM);
    assert_eq!(emb_rel.vector.len(), EMBEDDING_DIM);
    assert_eq!(emb_irrel.vector.len(), EMBEDDING_DIM);

    // Verify L2 unit norm: sum(x^2) == 1.0
    let norm_q: f32 = emb_q.vector.iter().map(|x| x * x).sum();
    assert!((norm_q - 1.0).abs() < 1e-4);

    let sim_rel = emb_q.cosine_similarity(&emb_rel);
    let sim_irrel = emb_q.cosine_similarity(&emb_irrel);

    assert!(
        sim_rel > sim_irrel,
        "Relevant doc similarity ({sim_rel}) must exceed irrelevant doc ({sim_irrel})"
    );
}

#[test]
fn test_face_biometric_clustering_and_privacy_boundaries() {
    let mut cluster_engine = FaceClusterEngine::with_threshold(0.40);

    // Create 3 synthetic face embeddings for Person A (close together)
    let mut face_a1_emb = vec![0.0f32; 128];
    face_a1_emb[10] = 0.95;
    face_a1_emb[11] = 0.10;
    normalize_embedding(&mut face_a1_emb);

    let mut face_a2_emb = vec![0.0f32; 128];
    face_a2_emb[10] = 0.92;
    face_a2_emb[11] = 0.15;
    normalize_embedding(&mut face_a2_emb);

    // Create 1 face embedding for Person B (distinct)
    let mut face_b1_emb = vec![0.0f32; 128];
    face_b1_emb[80] = 0.99;
    normalize_embedding(&mut face_b1_emb);

    let face_a1 = DetectedFace {
        face_id: "f_01".to_string(),
        photo_id: "p_100".to_string(),
        bounding_box: FaceBoundingBox {
            x: 0.1,
            y: 0.1,
            width: 0.2,
            height: 0.2,
        },
        embedding: face_a1_emb,
        confidence: 0.98,
    };

    let face_a2 = DetectedFace {
        face_id: "f_02".to_string(),
        photo_id: "p_101".to_string(),
        bounding_box: FaceBoundingBox {
            x: 0.15,
            y: 0.15,
            width: 0.2,
            height: 0.2,
        },
        embedding: face_a2_emb,
        confidence: 0.96,
    };

    let face_b1 = DetectedFace {
        face_id: "f_03".to_string(),
        photo_id: "p_102".to_string(),
        bounding_box: FaceBoundingBox {
            x: 0.5,
            y: 0.5,
            width: 0.3,
            height: 0.3,
        },
        embedding: face_b1_emb,
        confidence: 0.94,
    };

    cluster_engine.cluster_faces(&[face_a1, face_a2, face_b1]);

    // Should yield 2 clusters: Person A with 2 faces, Person B with 1 face
    assert_eq!(cluster_engine.clusters().len(), 2);
    assert_eq!(cluster_engine.clusters()[0].face_ids.len(), 2);
    assert_eq!(cluster_engine.clusters()[1].face_ids.len(), 1);

    let p_a_id = cluster_engine.clusters()[0].person_id.clone();

    // Assign privacy-preserving user alias
    assert!(cluster_engine
        .rename_person(&p_a_id, "Sam (Family)".to_string())
        .is_ok());
    assert_eq!(
        cluster_engine.clusters()[0].name,
        Some("Sam (Family)".to_string())
    );
}

#[test]
fn test_local_recommendation_graph_and_decay() {
    let mut engine = RecommendationEngine::new();

    let movie1 = MediaItemProfile {
        media_id: "mov_dune1".to_string(),
        title: "Dune: Part One".to_string(),
        genres: vec!["Sci-Fi".to_string(), "Adventure".to_string()],
        cast: vec!["Timothée Chalamet".to_string(), "Zendaya".to_string()],
        director: Some("Denis Villeneuve".to_string()),
        embedding: vec![0.5f32; 384],
        rating: Some(8.0),
        release_year: Some(2021),
    };

    let movie2 = MediaItemProfile {
        media_id: "mov_dune2".to_string(),
        title: "Dune: Part Two".to_string(),
        genres: vec!["Sci-Fi".to_string(), "Adventure".to_string()],
        cast: vec!["Timothée Chalamet".to_string(), "Zendaya".to_string()],
        director: Some("Denis Villeneuve".to_string()),
        embedding: vec![0.52f32; 384],
        rating: Some(8.6),
        release_year: Some(2024),
    };

    let movie3 = MediaItemProfile {
        media_id: "mov_arrival".to_string(),
        title: "Arrival".to_string(),
        genres: vec!["Sci-Fi".to_string(), "Drama".to_string()],
        cast: vec!["Amy Adams".to_string()],
        director: Some("Denis Villeneuve".to_string()),
        embedding: vec![0.4f32; 384],
        rating: Some(7.9),
        release_year: Some(2016),
    };

    let movie4 = MediaItemProfile {
        media_id: "mov_cook".to_string(),
        title: "Chef".to_string(),
        genres: vec!["Comedy".to_string(), "Drama".to_string()],
        cast: vec!["Jon Favreau".to_string()],
        director: Some("Jon Favreau".to_string()),
        embedding: vec![0.0f32; 384],
        rating: Some(7.3),
        release_year: Some(2014),
    };

    engine.add_item(movie1.clone());
    engine.add_item(movie2.clone());
    engine.add_item(movie3.clone());
    engine.add_item(movie4.clone());

    // Pairwise similarity check
    let (sim_dune, reason) = engine.compute_pairwise_similarity(&movie1, &movie2);
    assert!(sim_dune > 0.85);
    assert!(reason.contains("Denis Villeneuve"));
    assert!(reason.contains("Shared genres"));

    // User watched Dune 1 completely
    let watch_history = vec![UserWatchRecord {
        media_id: "mov_dune1".to_string(),
        progress_fraction: 1.0,
        last_watched_timestamp: 1_700_000_000,
        completed: true,
    }];

    let recs = engine.generate_recommendations(&watch_history, 1_700_000_200, 3);
    assert!(!recs.is_empty());
    assert_eq!(recs[0].media_id, "mov_dune2");
    assert_ne!(recs[0].media_id, "mov_dune1"); // Never suggest already completed movie
}

#[test]
fn test_governor_preemption_and_checkpoint_yielding() {
    let governor = AiResourceGovernor::new(1536, true);

    // Initial state: No playback, permit granted
    let permit = governor
        .acquire_inference_permit()
        .expect("Permit acquired");
    assert!(permit.checkpoint().is_ok());

    // Notify streaming session starts
    governor.notify_playback_start();
    assert!(governor.should_yield());

    // Running background task checkpoints and detects preemption
    let err = permit.checkpoint().unwrap_err();
    assert!(matches!(err, AiError::PreemptedByPlayback));

    drop(permit);

    // New task attempts to run while streaming is active
    let fail_res = governor.acquire_inference_permit();
    assert!(matches!(fail_res, Err(AiError::PreemptedByPlayback)));

    // Streaming stops
    governor.notify_playback_stop();
    assert!(!governor.should_yield());

    // Task can run now
    let resumed_permit = governor
        .acquire_inference_permit()
        .expect("Permit granted after playback stops");
    assert!(resumed_permit.checkpoint().is_ok());
}
