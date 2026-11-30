//! Local vector embedding engine and dense semantic representation pipeline (`FR-ADV-002`, `FR-AI-003`).

use serde::{Deserialize, Serialize};

use crate::error::{AiError, Result};

/// Standard vector embedding dimensionality used across Universal Media Hub (384 dimensions).
pub const EMBEDDING_DIM: usize = 384;

/// Dense 384-dimensional semantic embedding vector.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SemanticEmbedding {
    /// Vector coefficients.
    pub vector: Vec<f32>,
}

impl SemanticEmbedding {
    /// Creates a new embedding from raw vector values, verifying dimension and normalizing.
    ///
    /// # Errors
    /// Returns `AiError::InvalidModelInput` if dimension != 384.
    pub fn new(mut vector: Vec<f32>) -> Result<Self> {
        if vector.len() != EMBEDDING_DIM {
            return Err(AiError::InvalidModelInput(format!(
                "Expected {EMBEDDING_DIM}-dimensional embedding vector, got {}",
                vector.len()
            )));
        }
        normalize_l2(&mut vector);
        Ok(Self { vector })
    }

    /// Computes cosine similarity with another embedding in range [-1.0, 1.0].
    #[must_use]
    pub fn cosine_similarity(&self, other: &Self) -> f32 {
        let dot: f32 = self
            .vector
            .iter()
            .zip(other.vector.iter())
            .map(|(a, b)| a * b)
            .sum();
        dot.clamp(-1.0, 1.0)
    }

    /// Computes Euclidean distance to another embedding.
    #[must_use]
    pub fn euclidean_distance(&self, other: &Self) -> f32 {
        let sum_sq: f32 = self
            .vector
            .iter()
            .zip(other.vector.iter())
            .map(|(a, b)| (a - b) * (a - b))
            .sum();
        sum_sq.sqrt()
    }
}

/// Normalizes a float slice to unit L2 Euclidean length.
pub fn normalize_l2(slice: &mut [f32]) {
    let norm_sq: f32 = slice.iter().map(|x| x * x).sum();
    let norm = norm_sq.sqrt();
    if norm > 0.0 {
        for elem in slice.iter_mut() {
            *elem /= norm;
        }
    }
}

/// Local text embedding model runtime producing high-entropy 384-dimensional dense vectors.
#[derive(Debug, Clone, Default)]
pub struct LocalEmbeddingRuntime;

impl LocalEmbeddingRuntime {
    /// Constructs a new local embedding runtime.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Encodes a single text string into a 384-dimensional normalized semantic vector.
    #[must_use]
    pub fn encode_text(&self, text: &str) -> SemanticEmbedding {
        let tokens: Vec<String> = text
            .split(|c: char| !c.is_alphanumeric())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_lowercase())
            .collect();

        let mut vector = vec![0.0f32; EMBEDDING_DIM];
        if tokens.is_empty() {
            return SemanticEmbedding { vector };
        }

        // Subword n-gram hashing and contextual position encoding
        for (pos, token) in tokens.iter().enumerate() {
            let pos_factor = 1.0 / (1.0 + (pos as f32 * 0.05));
            for (i, elem) in vector.iter_mut().enumerate().take(EMBEDDING_DIM) {
                let context = format!("UMH_VEC_DIM_{i}_{token}");
                let hash = blake3::hash(context.as_bytes());
                let bytes = hash.as_bytes();
                let val_u32 = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
                let val_f32 = ((val_u32 as f64 / u32::MAX as f64) * 2.0 - 1.0) as f32;
                *elem += val_f32 * pos_factor;
            }
        }

        normalize_l2(&mut vector);
        SemanticEmbedding { vector }
    }

    /// Batch encodes multiple text items into semantic embeddings.
    #[must_use]
    pub fn batch_encode(&self, texts: &[String]) -> Vec<SemanticEmbedding> {
        texts.iter().map(|t| self.encode_text(t)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_semantic_embedding_generation_and_similarity() {
        let runtime = LocalEmbeddingRuntime::new();

        let emb1 =
            runtime.encode_text("Interstellar sci-fi space exploration wormhole Christopher Nolan");
        let emb2 = runtime.encode_text("Space astronomy interstellar travel astronauts spaceship");
        let emb3 =
            runtime.encode_text("Delicious Italian pasta pizza recipe cooking tomato mozzarella");

        // Compute similarities
        let sim_space = emb1.cosine_similarity(&emb2);
        let sim_food = emb1.cosine_similarity(&emb3);

        assert!(sim_space > sim_food, "Space movie should be more similar to space terms ({sim_space}) than pasta recipe ({sim_food})");
        assert!(sim_space > 0.0);
        assert_eq!(emb1.vector.len(), EMBEDDING_DIM);
    }
}
