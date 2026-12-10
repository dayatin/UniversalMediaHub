-- Subphase 4.2.1: Privacy-First Local AI Scene Tags, Semantic Embeddings & Biometric Face Clusters

CREATE TABLE IF NOT EXISTS ai_photo_embeddings (
    photo_id TEXT PRIMARY KEY NOT NULL,
    caption TEXT NOT NULL DEFAULT '',
    embedding_blob BLOB NOT NULL,
    model_name TEXT NOT NULL DEFAULT 'local-vision',
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS ai_photo_tags (
    photo_id TEXT NOT NULL,
    label TEXT NOT NULL,
    category TEXT NOT NULL,
    confidence REAL NOT NULL,
    source TEXT NOT NULL DEFAULT 'local-vision',
    created_at TEXT NOT NULL,
    PRIMARY KEY (photo_id, label)
);

CREATE INDEX IF NOT EXISTS idx_ai_photo_tags_label
    ON ai_photo_tags(label);

CREATE TABLE IF NOT EXISTS face_clusters (
    person_id TEXT PRIMARY KEY NOT NULL,
    name TEXT,
    representative_photo_id TEXT NOT NULL,
    representative_bbox_json TEXT NOT NULL,
    centroid_blob BLOB NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS face_detections (
    face_id TEXT PRIMARY KEY NOT NULL,
    photo_id TEXT NOT NULL,
    person_id TEXT NOT NULL REFERENCES face_clusters(person_id) ON DELETE CASCADE,
    bbox_json TEXT NOT NULL,
    embedding_blob BLOB NOT NULL,
    confidence REAL NOT NULL,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_face_detections_photo
    ON face_detections(photo_id);

CREATE INDEX IF NOT EXISTS idx_face_detections_person
    ON face_detections(person_id);
