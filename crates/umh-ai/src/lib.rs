//! `umh-ai`: Disabled-by-default local-first AI foundation, explicit privacy consent gate,
//! and zero-telemetry egress boundary for Universal Media Hub (`FR-AI-001`, `FR-AI-002`, `FR-AI-003`, `NFR-SEC-005`, `ADR-013`).

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod embeddings;
pub mod engine;
pub mod error;
pub mod face;
pub mod governor;
pub mod hardware;
pub mod local_indexer;
pub mod markers;
pub mod onnx_runtime;
pub mod privacy;
pub mod recommendations;
pub mod search;
pub mod vision;
pub mod whisper;

pub use embeddings::{LocalEmbeddingRuntime, SemanticEmbedding, EMBEDDING_DIM};
pub use engine::{
    AiConfig, AiEngine, AiManager, AiProviderType, CloudAiEngine, ImageClassification,
    LocalAiEngine, MediaMarkers, SubtitleCue,
};
pub use error::{AiError, Result};
pub use face::{
    face_cosine_similarity, face_distance, DetectedFace, FaceBoundingBox, FaceClusterEngine,
    PersonCluster,
};
pub use governor::{AiResourceGovernor, GovernorMetrics, InferencePermit};
pub use hardware::{ExecutionProvider, HardwareCapabilities};
pub use local_indexer::{
    analyze_photo_rgb, decode_photo_rgb24, extract_local_faces, index_photo_from_path,
    LocalPhotoAiExtraction, ONNX_SCENE_LABELS,
};
pub use markers::{
    AudioFingerprint, BlackFrameTransition, DetectedMarkers, MarkerDetector, MarkerInterval,
    MarkerType, SeasonEpisodeFingerprint, SilenceInterval,
};
pub use onnx_runtime::{encode_linear_onnx_model, OnnxSession, OnnxTensor};
pub use privacy::{
    AiAuditEvent, ConsentStatus, DisclosedScope, EgressFirewall, PrivacyConsentGate,
    PrivacyConsentRecord,
};
pub use recommendations::{
    cosine_similarity, jaccard_similarity, MediaItemProfile, RecommendationEngine,
    RecommendationItem, UserWatchRecord,
};
pub use search::{
    HybridSearchConfig, HybridSearchEngine, LexicalScorer, SearchResult, VectorItem, VectorStore,
};
pub use vision::{
    cluster_photos, DominantColor, ImageAnalysisResult, ImageSceneTag, NsfwFlag, NsfwRating,
    SceneCategory, VisionClassifier, VisualEmbedding,
};
pub use whisper::{
    format_vtt_timestamp, parse_vtt_timestamp, MockWhisperRunner, ProcessWhisperRunner, VttCue,
    VttDocument, WhisperOptions, WhisperRunner, WhisperSubtitleGenerator,
};
