-- Universal Media Hub (UMH) — Cross-Domain FTS5 Search, Facets & Custom User Tags
-- Migration ID: 0005_fts5_search_and_tags.sql
-- Supports Subphase 3.2.1 fast FTS5 search (< 30ms @ 10k+ items), metadata facets, and per-profile tags.

-- ---------------------------------------------------------------------------
-- 22. Cross-Domain Media FTS5 Virtual Index
-- ---------------------------------------------------------------------------
CREATE VIRTUAL TABLE IF NOT EXISTS media_fts_index USING fts5(
    entity_id UNINDEXED,
    domain UNINDEXED,
    title,
    sort_title,
    overview,
    cast_crew,
    genres,
    tags,
    filename,
    exif_meta,
    tokenize = 'unicode61 remove_diacritics 2'
);

-- ---------------------------------------------------------------------------
-- 23. Structured Search Facet Metadata Companion Table
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS media_search_meta (
    entity_id TEXT PRIMARY KEY,
    domain TEXT NOT NULL,
    genre_csv TEXT NOT NULL DEFAULT '',
    release_year INTEGER,
    resolution TEXT NOT NULL DEFAULT '',
    codec TEXT NOT NULL DEFAULT '',
    tags_csv TEXT NOT NULL DEFAULT '',
    fts_rowid INTEGER,
    updated_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_media_search_meta_domain_year
    ON media_search_meta(domain, release_year);
CREATE INDEX IF NOT EXISTS idx_media_search_meta_res_codec
    ON media_search_meta(resolution, codec);

-- ---------------------------------------------------------------------------
-- 24. Per-Profile Custom Media Tags
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS media_user_tags (
    profile_id TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    tag TEXT NOT NULL,
    created_at TEXT NOT NULL,
    PRIMARY KEY (profile_id, entity_id, tag)
);

CREATE INDEX IF NOT EXISTS idx_media_user_tags_entity ON media_user_tags(entity_id);
CREATE INDEX IF NOT EXISTS idx_media_user_tags_tag ON media_user_tags(profile_id, tag);
