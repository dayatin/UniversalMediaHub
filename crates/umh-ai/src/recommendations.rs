//! Local-first media recommendation and watch similarity graph engine (`FR-ADV-002`, `NFR-SEC-005`).
//!
//! # Privacy Invariant
//! Recommendation scoring is computed 100% locally from the host SQLite watch history.
//! No watch history or user profiling data is ever transmitted off-device.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

use crate::error::{AiError, Result};

/// Profile metadata describing a media title in the recommendation graph.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaItemProfile {
    /// Unique media identifier.
    pub media_id: String,
    /// Display title.
    pub title: String,
    /// Genre classifications.
    pub genres: Vec<String>,
    /// Primary cast members.
    pub cast: Vec<String>,
    /// Director or creator name.
    pub director: Option<String>,
    /// 384-dimensional semantic embedding vector (derived from plot and metadata).
    pub embedding: Vec<f32>,
    /// Community or critic rating (0.0 to 10.0 scale).
    pub rating: Option<f32>,
    /// Release year.
    pub release_year: Option<u32>,
}

/// A user's viewing record for a specific media title.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UserWatchRecord {
    /// Identifier of the watched media item.
    pub media_id: String,
    /// Watch completion fraction (0.0 to 1.0).
    pub progress_fraction: f32,
    /// Unix timestamp in seconds of most recent viewing.
    pub last_watched_timestamp: u64,
    /// Whether the user watched through to the end.
    pub completed: bool,
}

/// A scored recommendation item returned for presentation in client carousels.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecommendationItem {
    /// Media identifier.
    pub media_id: String,
    /// Title of the recommended media.
    pub title: String,
    /// Final recommendation score (higher is stronger affinity).
    pub score: f32,
    /// Human-readable explanation (e.g. "Similar themes to Interstellar", "Shared cast: Christopher Nolan").
    pub explanation: String,
}

/// Calculates Jaccard similarity index between two string sets: $|A \cap B| / |A \cup B|$.
#[must_use]
pub fn jaccard_similarity(a: &[String], b: &[String]) -> f32 {
    if a.is_empty() && b.is_empty() {
        return 0.0;
    }
    let set_a: HashSet<&str> = a.iter().map(String::as_str).collect();
    let set_b: HashSet<&str> = b.iter().map(String::as_str).collect();

    let intersection_count = set_a.intersection(&set_b).count();
    let union_count = set_a.union(&set_b).count();

    if union_count == 0 {
        0.0
    } else {
        intersection_count as f32 / union_count as f32
    }
}

/// Computes cosine similarity between two unit-normalized embedding vectors.
#[must_use]
pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let dot: f32 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
    dot.clamp(-1.0, 1.0)
}

/// Local recommendation engine coordinating similarity scoring and carousel generation.
#[derive(Debug, Clone, Default)]
pub struct RecommendationEngine {
    library: HashMap<String, MediaItemProfile>,
}

impl RecommendationEngine {
    /// Creates a new empty recommendation engine.
    #[must_use]
    pub fn new() -> Self {
        Self {
            library: HashMap::new(),
        }
    }

    /// Indexes a media item profile into the recommendation graph.
    pub fn add_item(&mut self, item: MediaItemProfile) {
        self.library.insert(item.media_id.clone(), item);
    }

    /// Computes multi-factor content similarity between two items in the graph.
    #[must_use]
    pub fn compute_pairwise_similarity(
        &self,
        a: &MediaItemProfile,
        b: &MediaItemProfile,
    ) -> (f32, String) {
        if a.media_id == b.media_id {
            return (1.0, "Identical item".to_string());
        }

        // 1. Semantic embedding similarity (weight 0.45)
        let sem_sim = cosine_similarity(&a.embedding, &b.embedding).max(0.0);

        // 2. Genre similarity (weight 0.30)
        let genre_sim = jaccard_similarity(&a.genres, &b.genres);

        // 3. Cast overlap similarity (weight 0.15)
        let cast_sim = jaccard_similarity(&a.cast, &b.cast);

        // 4. Shared director bonus (weight 0.10)
        let dir_bonus = match (&a.director, &b.director) {
            (Some(d1), Some(d2)) if d1 == d2 => 1.0,
            _ => 0.0,
        };

        let score = (sem_sim * 0.45) + (genre_sim * 0.30) + (cast_sim * 0.15) + (dir_bonus * 0.10);

        let mut reason_parts = Vec::new();
        if dir_bonus > 0.0 {
            if let Some(ref d) = a.director {
                reason_parts.push(format!("Directed by {d}"));
            }
        }
        if genre_sim >= 0.5 {
            reason_parts.push("Shared genres".to_string());
        }
        if cast_sim > 0.2 {
            reason_parts.push("Shared cast".to_string());
        }
        if reason_parts.is_empty() {
            reason_parts.push(format!("Similar themes to {}", a.title));
        }

        (score, reason_parts.join(" • "))
    }

    /// Generates "Because You Watched {title}" recommendations.
    ///
    /// # Errors
    /// Returns `AiError::InvalidParameter` if source item does not exist.
    pub fn get_similar_items(
        &self,
        source_media_id: &str,
        limit: usize,
    ) -> Result<Vec<RecommendationItem>> {
        let source = self.library.get(source_media_id).ok_or_else(|| {
            AiError::InvalidParameter(format!("Media ID '{source_media_id}' not found"))
        })?;

        let mut scored = Vec::new();
        for (id, item) in &self.library {
            if id == source_media_id {
                continue;
            }
            let (score, explanation) = self.compute_pairwise_similarity(source, item);
            if score > 0.1 {
                scored.push(RecommendationItem {
                    media_id: id.clone(),
                    title: item.title.clone(),
                    score,
                    explanation,
                });
            }
        }

        scored.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        scored.truncate(limit);
        Ok(scored)
    }

    /// Generates personalized recommendations based on the user's complete watch history.
    #[must_use]
    pub fn generate_recommendations(
        &self,
        history: &[UserWatchRecord],
        current_time_sec: u64,
        limit: usize,
    ) -> Vec<RecommendationItem> {
        let watched_ids: HashSet<&str> = history.iter().map(|h| h.media_id.as_str()).collect();
        let mut aggregate_scores: HashMap<String, (f32, String)> = HashMap::new();

        // 30-day half-life decay: ~2,592,000 seconds
        let half_life_secs = 2_592_000.0f64;

        for watch in history {
            let source_item = match self.library.get(&watch.media_id) {
                Some(i) => i,
                None => continue,
            };

            // Calculate recency decay weight
            let elapsed_sec = current_time_sec.saturating_sub(watch.last_watched_timestamp) as f64;
            let decay = (-elapsed_sec / half_life_secs).exp() as f32;

            // Affinity is scaled by completion fraction
            let user_affinity =
                (watch.progress_fraction * 0.8 + if watch.completed { 0.2 } else { 0.0 }) * decay;

            for (cand_id, cand_item) in &self.library {
                if watched_ids.contains(cand_id.as_str()) {
                    continue; // Skip already watched items
                }

                let (sim, explanation) = self.compute_pairwise_similarity(source_item, cand_item);
                let contribution = sim * user_affinity;

                let entry = aggregate_scores
                    .entry(cand_id.clone())
                    .or_insert((0.0, explanation));
                entry.0 += contribution;
            }
        }

        let mut results: Vec<RecommendationItem> = aggregate_scores
            .into_iter()
            .map(|(media_id, (score, explanation))| {
                let title = self
                    .library
                    .get(&media_id)
                    .map_or("Unknown", |m| m.title.as_str())
                    .to_string();
                RecommendationItem {
                    media_id,
                    title,
                    score,
                    explanation,
                }
            })
            .collect();

        results.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        results.truncate(limit);
        results
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_recommendation_pairwise_similarity() {
        let mut v1 = vec![0.0f32; 384];
        let mut v2 = vec![0.0f32; 384];
        v1[0] = 1.0;
        v2[0] = 0.9;
        v2[1] = 0.1;

        let item1 = MediaItemProfile {
            media_id: "m_interstellar".to_string(),
            title: "Interstellar".to_string(),
            genres: vec!["Sci-Fi".to_string(), "Drama".to_string()],
            cast: vec!["Matthew McConaughey".to_string()],
            director: Some("Christopher Nolan".to_string()),
            embedding: v1,
            rating: Some(8.7),
            release_year: Some(2014),
        };

        let item2 = MediaItemProfile {
            media_id: "m_oppenheimer".to_string(),
            title: "Oppenheimer".to_string(),
            genres: vec!["Biography".to_string(), "Drama".to_string()],
            cast: vec!["Cillian Murphy".to_string()],
            director: Some("Christopher Nolan".to_string()),
            embedding: v2,
            rating: Some(8.9),
            release_year: Some(2023),
        };

        let mut engine = RecommendationEngine::new();
        engine.add_item(item1.clone());
        engine.add_item(item2.clone());

        let (score, reason) = engine.compute_pairwise_similarity(&item1, &item2);
        assert!(score > 0.4);
        assert!(reason.contains("Christopher Nolan"));

        let similar = engine.get_similar_items("m_interstellar", 5).unwrap();
        assert_eq!(similar.len(), 1);
        assert_eq!(similar[0].media_id, "m_oppenheimer");
    }

    #[test]
    fn test_personalized_watch_history_recommendations() {
        let mut engine = RecommendationEngine::new();

        let make_item = |id: &str, title: &str, genres: &[&str], dir: &str| MediaItemProfile {
            media_id: id.to_string(),
            title: title.to_string(),
            genres: genres.iter().map(|s| (*s).to_string()).collect(),
            cast: vec!["Actor A".to_string()],
            director: Some(dir.to_string()),
            embedding: vec![0.1f32; 384],
            rating: Some(8.0),
            release_year: Some(2020),
        };

        engine.add_item(make_item("m1", "Inception", &["Action", "Sci-Fi"], "Nolan"));
        engine.add_item(make_item(
            "m2",
            "Interstellar",
            &["Drama", "Sci-Fi"],
            "Nolan",
        ));
        engine.add_item(make_item(
            "m3",
            "The Dark Knight",
            &["Action", "Crime"],
            "Nolan",
        ));
        engine.add_item(make_item("m4", "Random Comedy", &["Comedy"], "Smith"));

        let history = vec![UserWatchRecord {
            media_id: "m1".to_string(),
            progress_fraction: 1.0,
            last_watched_timestamp: 1_700_000_000,
            completed: true,
        }];

        let recs = engine.generate_recommendations(&history, 1_700_000_100, 5);
        assert!(!recs.is_empty());
        // Inception was watched, so Interstellar or Dark Knight should be top recommendations
        assert!(recs[0].media_id == "m2" || recs[0].media_id == "m3");
        assert_ne!(recs[0].media_id, "m1"); // Never recommend already completed movie
    }
}
