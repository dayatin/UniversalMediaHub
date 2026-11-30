//! Local face detection, 128-dimensional biometric embedding, and clustering (`FR-ADV-002`, `NFR-SEC-005`).
//!
//! # Privacy Invariant
//! All biometric embeddings and face identities MUST remain strictly on-device on the local host.
//! Transmission of biometric templates across external networks is forbidden under `NFR-SEC-005`.

use serde::{Deserialize, Serialize};

use crate::error::{AiError, Result};

/// Normalized bounding box coordinates for a detected face ([0.0, 1.0] scale).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FaceBoundingBox {
    /// Horizontal offset from left edge (0.0 to 1.0).
    pub x: f32,
    /// Vertical offset from top edge (0.0 to 1.0).
    pub y: f32,
    /// Width of bounding box (0.0 to 1.0).
    pub width: f32,
    /// Height of bounding box (0.0 to 1.0).
    pub height: f32,
}

/// A detected face instance containing its 128-dimensional biometric embedding.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DetectedFace {
    /// Unique identifier for this face detection instance.
    pub face_id: String,
    /// Identifier of the source photo/image file.
    pub photo_id: String,
    /// Spatial location within the photo.
    pub bounding_box: FaceBoundingBox,
    /// 128-dimensional unit-normalized biometric vector.
    pub embedding: Vec<f32>,
    /// Detection confidence score (0.0 to 1.0).
    pub confidence: f32,
}

/// An anonymous or named person cluster grouping similar face instances.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PersonCluster {
    /// Unique person identifier.
    pub person_id: String,
    /// Optional user-assigned name (e.g. "Alex", "Family Member 1").
    pub name: Option<String>,
    /// Identifiers of all faces grouped into this person cluster.
    pub face_ids: Vec<String>,
    /// Identifier of the representative face chosen for thumbnail preview.
    pub representative_face_id: String,
    /// 128-dimensional centroid embedding.
    pub centroid_embedding: Vec<f32>,
}

/// Computes the Euclidean distance between two L2-normalized 128-dimensional embeddings.
#[must_use]
pub fn face_distance(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return f32::MAX;
    }
    let sum_sq: f32 = a.iter().zip(b.iter()).map(|(x, y)| (x - y) * (x - y)).sum();
    sum_sq.sqrt()
}

/// Computes the cosine similarity between two face embeddings.
#[must_use]
pub fn face_cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let dot: f32 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
    let norm_a: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let norm_b: f32 = b.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm_a == 0.0 || norm_b == 0.0 {
        return 0.0;
    }
    dot / (norm_a * norm_b)
}

/// Normalizes a vector to unit Euclidean norm (L2).
pub fn normalize_embedding(vec: &mut [f32]) {
    let norm_sq: f32 = vec.iter().map(|x| x * x).sum();
    let norm = norm_sq.sqrt();
    if norm > 0.0 {
        for elem in vec.iter_mut() {
            *elem /= norm;
        }
    }
}

/// Local-first face clustering coordinator grouping faces into person identities.
#[derive(Debug, Clone, Default)]
pub struct FaceClusterEngine {
    clusters: Vec<PersonCluster>,
    /// Maximum distance threshold for clustering into the same person (default: 0.45).
    pub threshold: f32,
}

impl FaceClusterEngine {
    /// Creates a new clustering engine with default Euclidean threshold of 0.45.
    #[must_use]
    pub fn new() -> Self {
        Self {
            clusters: Vec::new(),
            threshold: 0.45,
        }
    }

    /// Creates a new clustering engine with custom threshold.
    #[must_use]
    pub fn with_threshold(threshold: f32) -> Self {
        Self {
            clusters: Vec::new(),
            threshold,
        }
    }

    /// Accessor for current clusters.
    #[must_use]
    pub fn clusters(&self) -> &[PersonCluster] {
        &self.clusters
    }

    /// Clusters a batch of detected faces into person identities using greedy centroid clustering.
    pub fn cluster_faces(&mut self, faces: &[DetectedFace]) {
        for face in faces {
            self.assign_or_create_cluster(face);
        }
    }

    /// Assigns a detected face to the closest existing cluster, or creates a new cluster.
    pub fn assign_or_create_cluster(&mut self, face: &DetectedFace) -> String {
        let mut best_idx = None;
        let mut min_dist = self.threshold;

        for (idx, cluster) in self.clusters.iter().enumerate() {
            let dist = face_distance(&face.embedding, &cluster.centroid_embedding);
            if dist < min_dist {
                min_dist = dist;
                best_idx = Some(idx);
            }
        }

        if let Some(idx) = best_idx {
            // Add to existing cluster and update centroid
            let cluster = &mut self.clusters[idx];
            cluster.face_ids.push(face.face_id.clone());

            let count = cluster.face_ids.len() as f32;
            for (c, f) in cluster
                .centroid_embedding
                .iter_mut()
                .zip(face.embedding.iter())
            {
                *c = ((*c * (count - 1.0)) + *f) / count;
            }
            normalize_embedding(&mut cluster.centroid_embedding);
            cluster.person_id.clone()
        } else {
            // Spawn new person cluster
            let person_id = format!("person_{:04}", self.clusters.len() + 1);
            let cluster = PersonCluster {
                person_id: person_id.clone(),
                name: None,
                face_ids: vec![face.face_id.clone()],
                representative_face_id: face.face_id.clone(),
                centroid_embedding: face.embedding.clone(),
            };
            self.clusters.push(cluster);
            person_id
        }
    }

    /// Sets a user-assigned name for a person cluster.
    ///
    /// # Errors
    /// Returns `AiError::InvalidParameter` if person ID does not exist.
    pub fn rename_person(&mut self, person_id: &str, name: String) -> Result<()> {
        let cluster = self
            .clusters
            .iter_mut()
            .find(|c| c.person_id == person_id)
            .ok_or_else(|| {
                AiError::InvalidParameter(format!("Person ID '{person_id}' not found"))
            })?;
        cluster.name = Some(name);
        Ok(())
    }

    /// Merges two person clusters into one.
    ///
    /// # Errors
    /// Returns `AiError::InvalidParameter` if either person ID is invalid.
    pub fn merge_clusters(&mut self, source_id: &str, target_id: &str) -> Result<()> {
        if source_id == target_id {
            return Ok(());
        }

        let source_pos = self
            .clusters
            .iter()
            .position(|c| c.person_id == source_id)
            .ok_or_else(|| {
                AiError::InvalidParameter(format!("Source person '{source_id}' not found"))
            })?;

        let source = self.clusters.remove(source_pos);

        let target = self
            .clusters
            .iter_mut()
            .find(|c| c.person_id == target_id)
            .ok_or_else(|| {
                AiError::InvalidParameter(format!("Target person '{target_id}' not found"))
            })?;

        let old_count = target.face_ids.len() as f32;
        let add_count = source.face_ids.len() as f32;
        let total_count = old_count + add_count;

        for (t, s) in target
            .centroid_embedding
            .iter_mut()
            .zip(source.centroid_embedding.iter())
        {
            *t = ((*t * old_count) + (*s * add_count)) / total_count;
        }
        normalize_embedding(&mut target.centroid_embedding);

        target.face_ids.extend(source.face_ids);
        if target.name.is_none() && source.name.is_some() {
            target.name = source.name;
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_face_distance_and_cosine_similarity() {
        let mut v1 = vec![0.0f32; 128];
        let mut v2 = vec![0.0f32; 128];
        v1[0] = 1.0;
        v2[0] = 1.0;

        assert_eq!(face_distance(&v1, &v2), 0.0);
        assert!((face_cosine_similarity(&v1, &v2) - 1.0).abs() < 1e-6);

        // Orthogonal
        v2[0] = 0.0;
        v2[1] = 1.0;
        assert!((face_cosine_similarity(&v1, &v2) - 0.0).abs() < 1e-6);
        assert!((face_distance(&v1, &v2) - std::f32::consts::SQRT_2).abs() < 1e-5);
    }

    #[test]
    fn test_face_clustering_and_merging() {
        let mut engine = FaceClusterEngine::with_threshold(0.5);

        let mut emb1 = vec![0.0f32; 128];
        emb1[0] = 1.0;

        let mut emb2 = vec![0.0f32; 128];
        emb2[0] = 0.95;
        emb2[1] = 0.05;
        normalize_embedding(&mut emb2);

        let mut emb3 = vec![0.0f32; 128];
        emb3[50] = 1.0;

        let face1 = DetectedFace {
            face_id: "face_01".to_string(),
            photo_id: "photo_100".to_string(),
            bounding_box: FaceBoundingBox {
                x: 0.1,
                y: 0.1,
                width: 0.2,
                height: 0.2,
            },
            embedding: emb1,
            confidence: 0.95,
        };

        let face2 = DetectedFace {
            face_id: "face_02".to_string(),
            photo_id: "photo_101".to_string(),
            bounding_box: FaceBoundingBox {
                x: 0.2,
                y: 0.2,
                width: 0.2,
                height: 0.2,
            },
            embedding: emb2,
            confidence: 0.92,
        };

        let face3 = DetectedFace {
            face_id: "face_03".to_string(),
            photo_id: "photo_102".to_string(),
            bounding_box: FaceBoundingBox {
                x: 0.3,
                y: 0.3,
                width: 0.2,
                height: 0.2,
            },
            embedding: emb3,
            confidence: 0.88,
        };

        engine.cluster_faces(&[face1, face2, face3]);

        // face1 and face2 should cluster together, face3 is distinct
        assert_eq!(engine.clusters().len(), 2);
        assert_eq!(engine.clusters()[0].face_ids.len(), 2);
        assert_eq!(engine.clusters()[1].face_ids.len(), 1);

        // Rename person
        let p1_id = engine.clusters()[0].person_id.clone();
        assert!(engine.rename_person(&p1_id, "Alex".to_string()).is_ok());
        assert_eq!(engine.clusters()[0].name, Some("Alex".to_string()));

        // Merge clusters
        let p2_id = engine.clusters()[1].person_id.clone();
        assert!(engine.merge_clusters(&p2_id, &p1_id).is_ok());
        assert_eq!(engine.clusters().len(), 1);
        assert_eq!(engine.clusters()[0].face_ids.len(), 3);
    }
}
