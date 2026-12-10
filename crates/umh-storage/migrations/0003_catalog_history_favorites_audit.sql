-- Universal Media Hub (UMH) — Media Catalog, Watch History, Favorites & Audit Chain Persistence
-- Migration ID: 0003_catalog_history_favorites_audit.sql
-- Supports Subphase 1.1.2 durable catalog hydration, watch progress, favorites, incremental mtimes, and cryptographic audit chain resumption.

-- ---------------------------------------------------------------------------
-- 16. Persisted Media Catalog Domain Entities (FR-MED-001, FR-MED-005)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS catalog_entities (
    entity_id TEXT PRIMARY KEY,
    domain TEXT NOT NULL CHECK(domain IN ('Movie', 'Series', 'Track', 'Photo', 'PersonalVideo', 'Book')),
    title TEXT NOT NULL,
    sort_title TEXT NOT NULL,
    payload_json TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_catalog_entities_domain ON catalog_entities(domain);
CREATE INDEX IF NOT EXISTS idx_catalog_entities_sort ON catalog_entities(domain, sort_title);

-- ---------------------------------------------------------------------------
-- 17. Incremental Scanner Modification Timestamps (FR-MED-001, FR-MED-005)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS scanned_file_mtimes (
    file_path TEXT PRIMARY KEY,
    mtime_secs INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

-- ---------------------------------------------------------------------------
-- 18. Durable Profile Watch History & Resume State (FR-MED-004, FR-MED-007)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS profile_watch_history (
    profile_id TEXT NOT NULL,
    media_id TEXT NOT NULL,
    position_secs INTEGER NOT NULL DEFAULT 0,
    duration_secs INTEGER NOT NULL DEFAULT 0,
    state TEXT NOT NULL,
    progress_ratio REAL NOT NULL DEFAULT 0.0,
    play_count INTEGER NOT NULL DEFAULT 0,
    last_played_at TEXT NOT NULL,
    device_id TEXT,
    selected_audio_stream INTEGER,
    selected_subtitle_stream INTEGER,
    subtitle_enabled INTEGER NOT NULL DEFAULT 0 CHECK(subtitle_enabled IN (0, 1)),
    PRIMARY KEY (profile_id, media_id)
);

CREATE INDEX IF NOT EXISTS idx_profile_watch_history_profile ON profile_watch_history(profile_id, last_played_at);

-- ---------------------------------------------------------------------------
-- 19. Profile Favorites / Watchlist Persistence (Subphase 1.1.2)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS user_favorites (
    profile_id TEXT NOT NULL,
    media_id TEXT NOT NULL,
    added_at TEXT NOT NULL,
    PRIMARY KEY (profile_id, media_id)
);

CREATE INDEX IF NOT EXISTS idx_user_favorites_profile ON user_favorites(profile_id, added_at);

-- ---------------------------------------------------------------------------
-- 20. Lossless Cryptographic BLAKE3 Audit Chain Store (FR-IAM-010, ADR-012)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS audit_chain_records (
    sequence_number INTEGER PRIMARY KEY,
    timestamp_utc_ms INTEGER NOT NULL,
    event_type TEXT NOT NULL,
    resource_urn TEXT NOT NULL,
    prev_chain_hash BLOB NOT NULL,
    entry_hash BLOB NOT NULL,
    record_json TEXT NOT NULL
);
