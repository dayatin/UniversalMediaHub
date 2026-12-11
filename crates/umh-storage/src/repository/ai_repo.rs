//! SQLite persistence for local AI semantic embeddings, object/scene tags, and face clusters (`Subphase 4.2.1`).

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use sqlx::Row;
use std::collections::{HashMap, HashSet};
use umh_core::error::UMHError;

use crate::db::SqliteDb;

/// Serializes an `f32` embedding slice into compact little-endian bytes (`384 * 4 = 1536` bytes).
#[must_use]
pub fn encode_f32_blob(vec: &[f32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(vec.len() * 4);
    for &f in vec {
        out.extend_from_slice(&f.to_le_bytes());
    }
    out
}

/// Decodes little-endian bytes back into an `f32` vector.
#[must_use]
pub fn decode_f32_blob(blob: &[u8]) -> Vec<f32> {
    blob.as_chunks::<4>()
        .0
        .iter()
        .map(|c| f32::from_le_bytes(*c))
        .collect()
}

fn cosine_sim(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let dot: f32 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
    let na: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let nb: f32 = b.iter().map(|x| x * x).sum::<f32>().sqrt();
    if na == 0.0 || nb == 0.0 {
        0.0
    } else {
        (dot / (na * nb)).clamp(-1.0, 1.0)
    }
}

fn l2_normalize(vec: &mut [f32]) {
    let n: f32 = vec.iter().map(|x| x * x).sum::<f32>().sqrt();
    if n > 0.0 {
        for v in vec.iter_mut() {
            *v /= n;
        }
    }
}

/// Tag record persisted for a single photo (`ai_photo_tags`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiPhotoTagInput {
    /// Object or scene label (e.g., `"beach"`, `"sunset"`, `"dog"`).
    pub label: String,
    /// Broad scene category string.
    pub category: String,
    /// Confidence in `[0.0, 1.0]`.
    pub confidence: f32,
}

/// Face detection input passed into clustering persistence.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiFaceDetectionInput {
    /// Unique detection identifier.
    pub face_id: String,
    /// JSON bounding box (`{x,y,width,height}`).
    pub bbox_json: String,
    /// 128-dimensional L2-normalized biometric embedding.
    pub embedding: Vec<f32>,
    /// Face detection confidence.
    pub confidence: f32,
}

/// Hydrated person cluster returned to API consumers (filtered by caller ACL visibility).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HydratedFaceCluster {
    /// Cluster identifier (`person-...`).
    pub person_id: String,
    /// Optional user-assigned name (`"Alex"`, etc.).
    pub name: Option<String>,
    /// Representative photo ID for thumbnail crop preview.
    pub representative_photo_id: String,
    /// Representative bounding box JSON.
    pub representative_bbox_json: String,
    /// Total ACL-visible photos depicting this person.
    pub photo_count: usize,
    /// Total detected face instances visible to the caller.
    pub face_count: usize,
    /// ACL-visible photo IDs associated with this person.
    pub photo_ids: Vec<String>,
    /// Last updated epoch timestamp string.
    pub updated_at: String,
}

/// Semantic + tag + person hybrid search hit.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiSemanticHit {
    /// Matching photo ID.
    pub photo_id: String,
    /// Combined relevance score `[0.0, 1.0+]`.
    pub score: f32,
    /// Pure vector cosine similarity component.
    pub semantic_score: f32,
    /// Auto-discovered scene/object tags for this photo.
    pub tags: Vec<String>,
    /// Named person matches associated with this photo.
    pub matched_people: Vec<String>,
    /// Stored semantic caption.
    pub caption: String,
    /// Inference engine provenance (`onnx+vision` / `local-vision`).
    pub engine_mode: String,
}

/// Summary metrics of persisted local AI index tables.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiIndexStats {
    /// Number of photos with computed semantic embeddings.
    pub indexed_photos: usize,
    /// Number of stored object/scene tags.
    pub total_tags: usize,
    /// Number of detected face instances.
    pub total_faces: usize,
    /// Number of distinct person clusters.
    pub total_clusters: usize,
    /// Approximate persisted vector/index RAM footprint in bytes.
    pub estimated_ram_bytes: usize,
}

/// SQLite repository for local AI tags, embeddings, and biometric face clusters.
#[derive(Debug, Clone)]
pub struct LocalAiRepository {
    db: SqliteDb,
}

fn now_epoch_str() -> String {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        .to_string()
}

fn new_person_id(seed: &str) -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let h = blake3::hash(format!("person:{seed}:{nanos}").as_bytes())
        .to_hex()
        .to_string();
    format!("person-{}", &h[..12])
}

impl LocalAiRepository {
    /// Constructs a local AI repository backed by the shared SQLite pool.
    #[must_use]
    pub fn new(db: SqliteDb) -> Self {
        Self { db }
    }

    /// Returns true if `photo_id` already has a persisted semantic embedding.
    pub async fn is_photo_indexed(&self, photo_id: &str) -> Result<bool, UMHError> {
        let count: i64 = sqlx::query("SELECT COUNT(*) FROM ai_photo_embeddings WHERE photo_id = ?")
            .bind(photo_id)
            .fetch_one(self.db.read_pool())
            .await
            .map_err(|e| UMHError::Database(e.to_string()))?
            .get(0);
        Ok(count > 0)
    }

    /// Atomically persists semantic embedding, object tags, and face clusters for a single photo.
    pub async fn upsert_photo_ai(
        &self,
        photo_id: &str,
        caption: &str,
        semantic_embedding: &[f32],
        engine_mode: &str,
        tags: &[AiPhotoTagInput],
        faces: &[AiFaceDetectionInput],
    ) -> Result<(), UMHError> {
        let now = now_epoch_str();
        let emb_blob = encode_f32_blob(semantic_embedding);

        let existing_clusters_rows = sqlx::query(
            "SELECT c.person_id, c.centroid_blob, COUNT(d.face_id) AS face_cnt \
             FROM face_clusters c LEFT JOIN face_detections d ON d.person_id = c.person_id \
             GROUP BY c.person_id",
        )
        .fetch_all(self.db.read_pool())
        .await
        .map_err(|e| UMHError::Database(e.to_string()))?;

        let mut clusters: Vec<(String, Vec<f32>, usize)> = existing_clusters_rows
            .into_iter()
            .map(|r| {
                let pid: String = r.get("person_id");
                let blob: Vec<u8> = r.get("centroid_blob");
                let cnt: i64 = r.get("face_cnt");
                (pid, decode_f32_blob(&blob), cnt.max(1) as usize)
            })
            .collect();

        let mut tx = self
            .db
            .write_pool()
            .begin()
            .await
            .map_err(|e| UMHError::Database(e.to_string()))?;

        sqlx::query(
            "INSERT INTO ai_photo_embeddings (photo_id, caption, embedding_blob, model_name, updated_at) \
             VALUES (?, ?, ?, ?, ?) \
             ON CONFLICT(photo_id) DO UPDATE SET caption = excluded.caption, embedding_blob = excluded.embedding_blob, model_name = excluded.model_name, updated_at = excluded.updated_at",
        )
        .bind(photo_id)
        .bind(caption)
        .bind(&emb_blob)
        .bind(engine_mode)
        .bind(&now)
        .execute(&mut *tx)
        .await
        .map_err(|e| UMHError::Database(e.to_string()))?;

        sqlx::query("DELETE FROM ai_photo_tags WHERE photo_id = ?")
            .bind(photo_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| UMHError::Database(e.to_string()))?;

        for t in tags {
            sqlx::query(
                "INSERT OR REPLACE INTO ai_photo_tags (photo_id, label, category, confidence, source, created_at) \
                 VALUES (?, ?, ?, ?, ?, ?)",
            )
            .bind(photo_id)
            .bind(t.label.to_lowercase())
            .bind(&t.category)
            .bind(f64::from(t.confidence))
            .bind(engine_mode)
            .bind(&now)
            .execute(&mut *tx)
            .await
            .map_err(|e| UMHError::Database(e.to_string()))?;
        }

        // Replace prior face detections for this photo before re-assigning clusters
        sqlx::query("DELETE FROM face_detections WHERE photo_id = ?")
            .bind(photo_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| UMHError::Database(e.to_string()))?;

        for f in faces {
            // Cosine >= 0.88 matches existing cluster cleanly without accidental cross-person merges
            let mut best: Option<(usize, f32)> = None;
            for (idx, (_, centroid, _)) in clusters.iter().enumerate() {
                let sim = cosine_sim(&f.embedding, centroid);
                if sim >= 0.88 && best.is_none_or(|(_, s)| sim > s) {
                    best = Some((idx, sim));
                }
            }

            let assigned_person_id = if let Some((idx, _)) = best {
                let (pid, centroid, count) = &mut clusters[idx];
                let old_c = *count as f32;
                let new_c = old_c + 1.0;
                for (cv, fv) in centroid.iter_mut().zip(f.embedding.iter()) {
                    *cv = ((*cv * old_c) + *fv) / new_c;
                }
                l2_normalize(centroid);
                *count += 1;
                let new_centroid_blob = encode_f32_blob(centroid);
                sqlx::query(
                    "UPDATE face_clusters SET centroid_blob = ?, updated_at = ? WHERE person_id = ?",
                )
                .bind(&new_centroid_blob)
                .bind(&now)
                .bind(&*pid)
                .execute(&mut *tx)
                .await
                .map_err(|e| UMHError::Database(e.to_string()))?;
                pid.clone()
            } else {
                let pid = new_person_id(&f.face_id);
                let centroid_blob = encode_f32_blob(&f.embedding);
                sqlx::query(
                    "INSERT INTO face_clusters (person_id, name, representative_photo_id, representative_bbox_json, centroid_blob, updated_at) \
                     VALUES (?, NULL, ?, ?, ?, ?)",
                )
                .bind(&pid)
                .bind(photo_id)
                .bind(&f.bbox_json)
                .bind(&centroid_blob)
                .bind(&now)
                .execute(&mut *tx)
                .await
                .map_err(|e| UMHError::Database(e.to_string()))?;
                clusters.push((pid.clone(), f.embedding.clone(), 1));
                pid
            };

            let face_blob = encode_f32_blob(&f.embedding);
            sqlx::query(
                "INSERT INTO face_detections (face_id, photo_id, person_id, bbox_json, embedding_blob, confidence, created_at) \
                 VALUES (?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(&f.face_id)
            .bind(photo_id)
            .bind(&assigned_person_id)
            .bind(&f.bbox_json)
            .bind(&face_blob)
            .bind(f64::from(f.confidence))
            .bind(&now)
            .execute(&mut *tx)
            .await
            .map_err(|e| UMHError::Database(e.to_string()))?;
        }

        // Remove orphaned empty clusters
        sqlx::query(
            "DELETE FROM face_clusters WHERE person_id NOT IN (SELECT DISTINCT person_id FROM face_detections)",
        )
        .execute(&mut *tx)
        .await
        .map_err(|e| UMHError::Database(e.to_string()))?;

        tx.commit()
            .await
            .map_err(|e| UMHError::Database(e.to_string()))?;
        Ok(())
    }

    /// Lists person clusters visible to the caller (respecting `allowed_photo_ids` when ACL-filtered).
    pub async fn list_face_clusters(
        &self,
        allowed_photo_ids: Option<&HashSet<String>>,
    ) -> Result<Vec<HydratedFaceCluster>, UMHError> {
        let cluster_rows = sqlx::query(
            "SELECT person_id, name, representative_photo_id, representative_bbox_json, updated_at \
             FROM face_clusters ORDER BY updated_at DESC",
        )
        .fetch_all(self.db.read_pool())
        .await
        .map_err(|e| UMHError::Database(e.to_string()))?;

        if cluster_rows.is_empty() {
            return Ok(Vec::new());
        }

        let det_rows = sqlx::query("SELECT person_id, photo_id, bbox_json FROM face_detections")
            .fetch_all(self.db.read_pool())
            .await
            .map_err(|e| UMHError::Database(e.to_string()))?;

        let mut per_cluster_photos: HashMap<String, Vec<(String, String)>> = HashMap::new();
        for r in det_rows {
            let pid: String = r.get("person_id");
            let photo_id: String = r.get("photo_id");
            if let Some(allowed) = allowed_photo_ids {
                if !allowed.contains(&photo_id) {
                    continue;
                }
            }
            let bbox: String = r.get("bbox_json");
            per_cluster_photos
                .entry(pid)
                .or_default()
                .push((photo_id, bbox));
        }

        let mut out = Vec::new();
        for r in cluster_rows {
            let person_id: String = r.get("person_id");
            let Some(entries) = per_cluster_photos.get(&person_id) else {
                continue;
            };
            let face_count = entries.len();
            let mut uniq_photos = Vec::new();
            let mut seen = HashSet::new();
            for (p, _) in entries {
                if seen.insert(p.clone()) {
                    uniq_photos.push(p.clone());
                }
            }
            let rep_db: String = r.get("representative_photo_id");
            let rep_bbox_db: String = r.get("representative_bbox_json");
            let (representative_photo_id, representative_bbox_json) =
                if uniq_photos.contains(&rep_db) {
                    (rep_db, rep_bbox_db)
                } else {
                    (entries[0].0.clone(), entries[0].1.clone())
                };

            out.push(HydratedFaceCluster {
                person_id,
                name: r.get("name"),
                representative_photo_id,
                representative_bbox_json,
                photo_count: uniq_photos.len(),
                face_count,
                photo_ids: uniq_photos,
                updated_at: r.get("updated_at"),
            });
        }

        out.sort_by(|a, b| {
            b.name
                .is_some()
                .cmp(&a.name.is_some())
                .then_with(|| b.photo_count.cmp(&a.photo_count))
        });
        Ok(out)
    }

    /// Renames a face cluster (`person_id`) to a human-readable person name.
    pub async fn rename_person_cluster(
        &self,
        person_id: &str,
        name: &str,
    ) -> Result<bool, UMHError> {
        let now = now_epoch_str();
        let res =
            sqlx::query("UPDATE face_clusters SET name = ?, updated_at = ? WHERE person_id = ?")
                .bind(name)
                .bind(&now)
                .bind(person_id)
                .execute(self.db.write_pool())
                .await
                .map_err(|e| UMHError::Database(e.to_string()))?;
        Ok(res.rows_affected() > 0)
    }

    /// Merges `source_person_id` into `target_person_id` cleanly in SQLite.
    pub async fn merge_person_clusters(
        &self,
        source_person_id: &str,
        target_person_id: &str,
    ) -> Result<bool, UMHError> {
        if source_person_id == target_person_id {
            return Ok(true);
        }

        let src_row =
            sqlx::query("SELECT name, centroid_blob FROM face_clusters WHERE person_id = ?")
                .bind(source_person_id)
                .fetch_optional(self.db.read_pool())
                .await
                .map_err(|e| UMHError::Database(e.to_string()))?;
        let tgt_row =
            sqlx::query("SELECT name, centroid_blob FROM face_clusters WHERE person_id = ?")
                .bind(target_person_id)
                .fetch_optional(self.db.read_pool())
                .await
                .map_err(|e| UMHError::Database(e.to_string()))?;

        let (Some(src), Some(tgt)) = (src_row, tgt_row) else {
            return Ok(false);
        };

        let src_name: Option<String> = src.get("name");
        let tgt_name: Option<String> = tgt.get("name");
        let merged_name = tgt_name.or(src_name);

        let src_vec = decode_f32_blob(&src.get::<Vec<u8>, _>("centroid_blob"));
        let mut tgt_vec = decode_f32_blob(&tgt.get::<Vec<u8>, _>("centroid_blob"));
        for (tv, sv) in tgt_vec.iter_mut().zip(src_vec.iter()) {
            *tv = (*tv + *sv) * 0.5;
        }
        l2_normalize(&mut tgt_vec);
        let merged_blob = encode_f32_blob(&tgt_vec);
        let now = now_epoch_str();

        let mut tx = self
            .db
            .write_pool()
            .begin()
            .await
            .map_err(|e| UMHError::Database(e.to_string()))?;

        sqlx::query("UPDATE face_detections SET person_id = ? WHERE person_id = ?")
            .bind(target_person_id)
            .bind(source_person_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| UMHError::Database(e.to_string()))?;

        sqlx::query(
            "UPDATE face_clusters SET name = ?, centroid_blob = ?, updated_at = ? WHERE person_id = ?",
        )
        .bind(&merged_name)
        .bind(&merged_blob)
        .bind(&now)
        .bind(target_person_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| UMHError::Database(e.to_string()))?;

        sqlx::query("DELETE FROM face_clusters WHERE person_id = ?")
            .bind(source_person_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| UMHError::Database(e.to_string()))?;

        tx.commit()
            .await
            .map_err(|e| UMHError::Database(e.to_string()))?;
        Ok(true)
    }

    /// Hybrid cosine-vector + object-tag + person-name semantic photo search filtered by caller ACLs.
    pub async fn search_semantic(
        &self,
        query_vec: &[f32],
        query_text: &str,
        allowed_photo_ids: Option<&HashSet<String>>,
        limit: usize,
    ) -> Result<Vec<AiSemanticHit>, UMHError> {
        let emb_rows = sqlx::query(
            "SELECT photo_id, caption, embedding_blob, model_name FROM ai_photo_embeddings",
        )
        .fetch_all(self.db.read_pool())
        .await
        .map_err(|e| UMHError::Database(e.to_string()))?;

        let tag_rows = sqlx::query("SELECT photo_id, label FROM ai_photo_tags")
            .fetch_all(self.db.read_pool())
            .await
            .map_err(|e| UMHError::Database(e.to_string()))?;

        let people_rows = sqlx::query(
            "SELECT DISTINCT d.photo_id, c.name FROM face_detections d \
             INNER JOIN face_clusters c ON c.person_id = d.person_id \
             WHERE c.name IS NOT NULL AND c.name != ''",
        )
        .fetch_all(self.db.read_pool())
        .await
        .map_err(|e| UMHError::Database(e.to_string()))?;

        let mut tags_map: HashMap<String, Vec<String>> = HashMap::new();
        for r in tag_rows {
            tags_map
                .entry(r.get("photo_id"))
                .or_default()
                .push(r.get("label"));
        }

        let mut people_map: HashMap<String, Vec<String>> = HashMap::new();
        for r in people_rows {
            people_map
                .entry(r.get("photo_id"))
                .or_default()
                .push(r.get("name"));
        }

        let q_lower = query_text.trim().to_lowercase();
        let q_terms: Vec<&str> = q_lower
            .split_whitespace()
            .filter(|s| !s.is_empty())
            .collect();

        let mut hits = Vec::new();
        for r in emb_rows {
            let photo_id: String = r.get("photo_id");
            if let Some(allowed) = allowed_photo_ids {
                if !allowed.contains(&photo_id) {
                    continue;
                }
            }

            let caption: String = r.get("caption");
            let model_name: String = r.get("model_name");
            let doc_vec = decode_f32_blob(&r.get::<Vec<u8>, _>("embedding_blob"));
            let sem_sim = cosine_sim(query_vec, &doc_vec).max(0.0);

            let tags = tags_map.remove(&photo_id).unwrap_or_default();
            let people = people_map.remove(&photo_id).unwrap_or_default();

            let mut lex_boost = 0.0f32;
            let cap_lower = caption.to_lowercase();
            let mut matched_people = Vec::new();
            for person_name in &people {
                let p_low = person_name.to_lowercase();
                if q_terms.iter().any(|t| p_low.contains(t)) {
                    lex_boost += 0.6;
                    matched_people.push(person_name.clone());
                }
            }
            for t in &tags {
                let tl = t.to_lowercase();
                if q_terms.iter().any(|term| tl == *term) {
                    lex_boost += 0.5;
                } else if q_terms
                    .iter()
                    .any(|term| tl.contains(term) || term.contains(&tl))
                {
                    lex_boost += 0.28;
                }
            }
            for term in &q_terms {
                if cap_lower.contains(term) {
                    lex_boost += 0.2;
                }
            }

            let combined = (sem_sim * 0.55) + lex_boost;
            if q_terms.is_empty() || combined >= 0.18 {
                hits.push(AiSemanticHit {
                    photo_id,
                    score: combined,
                    semantic_score: sem_sim,
                    tags,
                    matched_people,
                    caption,
                    engine_mode: model_name,
                });
            }
        }

        hits.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        hits.truncate(limit.clamp(1, 100));
        Ok(hits)
    }

    /// Returns persisted AI index counts and approximate memory usage.
    pub async fn stats(&self) -> Result<AiIndexStats, UMHError> {
        let indexed_photos: i64 = sqlx::query("SELECT COUNT(*) FROM ai_photo_embeddings")
            .fetch_one(self.db.read_pool())
            .await
            .map_err(|e| UMHError::Database(e.to_string()))?
            .get(0);
        let total_tags: i64 = sqlx::query("SELECT COUNT(*) FROM ai_photo_tags")
            .fetch_one(self.db.read_pool())
            .await
            .map_err(|e| UMHError::Database(e.to_string()))?
            .get(0);
        let total_faces: i64 = sqlx::query("SELECT COUNT(*) FROM face_detections")
            .fetch_one(self.db.read_pool())
            .await
            .map_err(|e| UMHError::Database(e.to_string()))?
            .get(0);
        let total_clusters: i64 = sqlx::query("SELECT COUNT(*) FROM face_clusters")
            .fetch_one(self.db.read_pool())
            .await
            .map_err(|e| UMHError::Database(e.to_string()))?
            .get(0);

        let est_bytes = (indexed_photos.max(0) as usize) * 2048
            + (total_faces.max(0) as usize) * 640
            + (total_tags.max(0) as usize) * 64;

        Ok(AiIndexStats {
            indexed_photos: indexed_photos.max(0) as usize,
            total_tags: total_tags.max(0) as usize,
            total_faces: total_faces.max(0) as usize,
            total_clusters: total_clusters.max(0) as usize,
            estimated_ram_bytes: est_bytes,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_local_ai_repository_clusters_rename_merge_and_semantic_acl() {
        let dir = std::env::temp_dir().join("umh_local_ai_repo_unit");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let db = SqliteDb::open_and_migrate(&dir.join("ai.db"))
            .await
            .unwrap();
        let repo = LocalAiRepository::new(db);

        let mut vec_beach = vec![0.0f32; 384];
        vec_beach[0] = 1.0;
        let mut face_a = vec![0.0f32; 128];
        face_a[0] = 1.0;
        let mut face_a2 = vec![0.0f32; 128];
        face_a2[0] = 0.99;
        face_a2[1] = 0.05;
        l2_normalize(&mut face_a2);

        repo.upsert_photo_ai(
            "p_beach",
            "Summer sunny beach ocean",
            &vec_beach,
            "onnx+vision",
            &[AiPhotoTagInput {
                label: "beach".into(),
                category: "Landscape".into(),
                confidence: 0.92,
            }],
            &[AiFaceDetectionInput {
                face_id: "f_a1".into(),
                bbox_json: r#"{"x":0.2,"y":0.2,"width":0.2,"height":0.2}"#.into(),
                embedding: face_a,
                confidence: 0.95,
            }],
        )
        .await
        .unwrap();

        // Second photo with similar face merges automatically into same person cluster
        let mut vec_park = vec![0.0f32; 384];
        vec_park[5] = 1.0;
        repo.upsert_photo_ai(
            "p_park",
            "Green park walk",
            &vec_park,
            "onnx+vision",
            &[AiPhotoTagInput {
                label: "forest".into(),
                category: "Nature".into(),
                confidence: 0.88,
            }],
            &[AiFaceDetectionInput {
                face_id: "f_a2".into(),
                bbox_json: r#"{"x":0.3,"y":0.2,"width":0.2,"height":0.2}"#.into(),
                embedding: face_a2,
                confidence: 0.91,
            }],
        )
        .await
        .unwrap();

        let clusters = repo.list_face_clusters(None).await.unwrap();
        assert_eq!(clusters.len(), 1);
        assert_eq!(clusters[0].photo_count, 2);

        assert!(repo
            .rename_person_cluster(&clusters[0].person_id, "Alice")
            .await
            .unwrap());

        // ACL restriction hides p_park from viewer
        let mut allowed = HashSet::new();
        allowed.insert("p_beach".to_string());
        let viewer_clusters = repo.list_face_clusters(Some(&allowed)).await.unwrap();
        assert_eq!(viewer_clusters[0].photo_count, 1);
        assert_eq!(viewer_clusters[0].name.as_deref(), Some("Alice"));

        let hits = repo
            .search_semantic(&vec_beach, "beach Alice", Some(&allowed), 10)
            .await
            .unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].photo_id, "p_beach");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
