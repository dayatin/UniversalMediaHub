//! Integration and unit tests for local semantic search, in-memory vector store & hybrid search engine
//! (`FR-AI-003`, `NFR-PERF-001`, `NFR-RES-001`, `NFR-RES-003`, `ADR-013`).

use std::sync::Arc;
use std::time::Instant;
use umh_ai::engine::{AiConfig, LocalAiEngine};
use umh_ai::search::{HybridSearchEngine, LexicalScorer, VectorItem, VectorStore};

#[test]
fn test_vector_store_crud_lifecycle() {
    let store = VectorStore::new();
    assert_eq!(store.count(), 0);

    let dummy_embedding = vec![0.1; 384];

    let item1 = VectorItem {
        id: "item-1".into(),
        title: "The Matrix".into(),
        content_snippet: "Cyberpunk sci-fi action film".into(),
        domain: "movie".into(),
        embedding: dummy_embedding.clone(),
    };

    let item2 = VectorItem {
        id: "item-2".into(),
        title: "Inception".into(),
        content_snippet: "Dream infiltration mind-bending thriller".into(),
        domain: "movie".into(),
        embedding: dummy_embedding.clone(),
    };

    store.upsert(item1);
    assert_eq!(store.count(), 1);

    let retrieved = store.get("item-1").expect("Item should exist");
    assert_eq!(retrieved.title, "The Matrix");

    store.batch_upsert(vec![item2]);
    assert_eq!(store.count(), 2);

    assert!(store.remove("item-1"));
    assert_eq!(store.count(), 1);
    assert!(store.get("item-1").is_none());

    store.clear();
    assert_eq!(store.count(), 0);
}

#[test]
fn test_vector_store_k_nearest_neighbor_search() {
    let store = VectorStore::new();

    // Create 3 vectors with controlled components
    let mut vec_a = vec![0.0; 384];
    vec_a[0] = 1.0;

    let mut vec_b = vec![0.0; 384];
    vec_b[0] = 0.8;
    vec_b[1] = 0.6; // Norm = sqrt(0.64 + 0.36) = 1.0

    let mut vec_c = vec![0.0; 384];
    vec_c[2] = 1.0; // Orthogonal to vec_a (cosine sim = 0.0)

    store.upsert(VectorItem {
        id: "a".into(),
        title: "Item A".into(),
        content_snippet: "".into(),
        domain: "movie".into(),
        embedding: vec_a.clone(),
    });

    store.upsert(VectorItem {
        id: "b".into(),
        title: "Item B".into(),
        content_snippet: "".into(),
        domain: "movie".into(),
        embedding: vec_b,
    });

    store.upsert(VectorItem {
        id: "c".into(),
        title: "Item C".into(),
        content_snippet: "".into(),
        domain: "movie".into(),
        embedding: vec_c,
    });

    // Query with vec_a
    let nearest = store.search_k_nearest(&vec_a, 2, 0.5);
    assert_eq!(nearest.len(), 2);
    assert_eq!(nearest[0].0.id, "a");
    assert!((nearest[0].1 - 1.0).abs() < 1e-4);
    assert_eq!(nearest[1].0.id, "b");
    assert!((nearest[1].1 - 0.8).abs() < 1e-4);
}

#[test]
fn test_lexical_scorer_relevance() {
    // Exact title match
    let exact = LexicalScorer::score("The Matrix", "The Matrix", "Sci-fi action");
    assert!((exact - 1.0).abs() < 1e-4);

    // Prefix / substring title match
    let sub = LexicalScorer::score("Matrix", "The Matrix Reloaded", "Sci-fi action sequel");
    assert!(sub > 0.3);

    // Snippet match
    let snip = LexicalScorer::score("telescopes", "Deep Space", "Astronomy and space telescopes");
    assert!(snip > 0.0);

    // Zero match
    let zero = LexicalScorer::score("Baking pasta", "The Matrix", "Sci-fi action");
    assert_eq!(zero, 0.0);
}

#[tokio::test]
async fn test_hybrid_search_engine_indexing_and_retrieval() {
    let config = AiConfig::local_only("./test_models");
    let local_engine = Arc::new(LocalAiEngine::new(config).expect("Valid config"));
    let store = Arc::new(VectorStore::new());
    let search_engine = HybridSearchEngine::new(store.clone(), local_engine);

    // Index a collection of sample documents
    let docs = vec![
        (
            "doc-1".into(),
            "Interstellar".into(),
            "Deep space exploration near Saturn and black holes".into(),
            "movie".into(),
        ),
        (
            "doc-2".into(),
            "Apollo 13".into(),
            "NASA lunar space mission disaster and astronaut survival".into(),
            "movie".into(),
        ),
        (
            "doc-3".into(),
            "The Martian".into(),
            "Astronaut stranded on Mars growing potatoes in space".into(),
            "movie".into(),
        ),
        (
            "doc-4".into(),
            "Chef".into(),
            "Gourmet food truck culinary journey across America with sandwiches".into(),
            "movie".into(),
        ),
        (
            "doc-5".into(),
            "Ratatouille".into(),
            "Parisian rodent aspiring to be a five-star gourmet restaurant chef".into(),
            "movie".into(),
        ),
    ];

    search_engine
        .batch_index_documents(&docs)
        .await
        .expect("Batch indexing should succeed");
    assert_eq!(store.count(), 5);

    // Test Search 1: Space query
    let space_results = search_engine
        .search("space mission and astronauts", None)
        .await
        .expect("Search should succeed");

    assert!(!space_results.is_empty());
    // Top results must be space movies
    let top_ids: Vec<&str> = space_results.iter().map(|r| r.item_id.as_str()).collect();
    assert!(top_ids.contains(&"doc-1") || top_ids.contains(&"doc-2") || top_ids.contains(&"doc-3"));

    // Test Search 2: Culinary query
    let food_results = search_engine
        .search("culinary gourmet restaurant chef", None)
        .await
        .expect("Search should succeed");

    assert!(!food_results.is_empty());
    let top_food_id = &food_results[0].item_id;
    assert!(top_food_id == "doc-4" || top_food_id == "doc-5");
}

#[tokio::test]
async fn test_hybrid_search_empty_queries_and_indexes() {
    let config = AiConfig::local_only("./test_models");
    let local_engine = Arc::new(LocalAiEngine::new(config).unwrap());
    let store = Arc::new(VectorStore::new());
    let search_engine = HybridSearchEngine::new(store, local_engine);

    // Empty query
    let empty_q = search_engine.search("   ", None).await.unwrap();
    assert!(empty_q.is_empty());

    // Non-empty query on empty store
    let empty_store = search_engine.search("Matrix", None).await.unwrap();
    assert!(empty_store.is_empty());
}

#[tokio::test]
async fn test_hybrid_search_lexical_fallback_when_ai_disabled() {
    // Config with AI disabled by default
    let disabled_config = AiConfig::default();
    assert!(!disabled_config.enabled);

    let engine = Arc::new(LocalAiEngine::new(disabled_config).unwrap());
    let store = Arc::new(VectorStore::new());

    // Pre-populate store manually
    store.upsert(VectorItem {
        id: "apollo-13".into(),
        title: "Apollo 13".into(),
        content_snippet: "Houston we have a problem in lunar orbit".into(),
        domain: "movie".into(),
        embedding: vec![0.0; 384],
    });

    let search_engine = HybridSearchEngine::new(store, engine);

    // Search should gracefully fall back to lexical matching without error
    let results = search_engine
        .search("Apollo", None)
        .await
        .expect("Fallback search must succeed");

    assert_eq!(results.len(), 1);
    assert_eq!(results[0].item_id, "apollo-13");
    assert_eq!(results[0].semantic_score, 0.0);
    assert!(results[0].lexical_score > 0.0);
}

#[tokio::test]
async fn test_hybrid_search_preemption_fallback_during_playback_nfr_res_003() {
    let config = AiConfig::local_only("./test_models");
    let local_engine = Arc::new(LocalAiEngine::new(config).unwrap());
    let store = Arc::new(VectorStore::new());

    store.upsert(VectorItem {
        id: "martian".into(),
        title: "The Martian".into(),
        content_snippet: "Astronaut stranded on Mars".into(),
        domain: "movie".into(),
        embedding: vec![0.0; 384],
    });

    let search_engine = HybridSearchEngine::new(store, local_engine.clone());

    // Simulate active playback starting
    local_engine.set_playback_active(true);

    // Search must not fail; it must gracefully fall back to lexical search
    let results = search_engine
        .search("Martian", None)
        .await
        .expect("Search during playback must fall back seamlessly");

    assert_eq!(results.len(), 1);
    assert_eq!(results[0].item_id, "martian");
    assert_eq!(results[0].semantic_score, 0.0);
    assert!(results[0].lexical_score > 0.0);

    // Playback ends -> semantic search resumes
    local_engine.set_playback_active(false);
    let normal_results = search_engine
        .search("Martian", None)
        .await
        .expect("Normal search should succeed");
    assert_eq!(normal_results.len(), 1);
}

#[tokio::test]
async fn test_hybrid_search_sub_15ms_latency_nfr_perf_001() {
    let config = AiConfig::local_only("./test_models");
    let local_engine = Arc::new(LocalAiEngine::new(config).unwrap());
    let store = Arc::new(VectorStore::new());
    let search_engine = HybridSearchEngine::new(store.clone(), local_engine);

    // Populate 50 synthetic items
    let mut docs = Vec::new();
    for i in 0..50 {
        docs.push((
            format!("id-{i}"),
            format!("Movie Title {i}"),
            format!("Action sci-fi episode {i} about galaxies and exploration"),
            "movie".to_string(),
        ));
    }
    search_engine.batch_index_documents(&docs).await.unwrap();

    let start = Instant::now();
    let results = search_engine
        .search("galaxies exploration", None)
        .await
        .unwrap();
    let duration = start.elapsed();

    assert!(!results.is_empty());
    // Sub-15ms search latency SLA gate (NFR-PERF-001)
    assert!(
        duration.as_millis() < 15,
        "Search latency was {} ms (expected < 15 ms)",
        duration.as_millis()
    );
}
