-- Subphase 3.2.2: User Collections & Ordered Media Playlists (Video & Music)

CREATE TABLE IF NOT EXISTS media_collections (
    id TEXT PRIMARY KEY NOT NULL,
    profile_id TEXT NOT NULL,
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    poster_media_id TEXT,
    is_shared INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_collections_profile
    ON media_collections(profile_id, updated_at DESC);

CREATE TABLE IF NOT EXISTS media_collection_items (
    collection_id TEXT NOT NULL REFERENCES media_collections(id) ON DELETE CASCADE,
    media_id TEXT NOT NULL,
    media_kind TEXT NOT NULL DEFAULT 'movie',
    position INTEGER NOT NULL,
    added_at TEXT NOT NULL,
    PRIMARY KEY (collection_id, media_id)
);

CREATE INDEX IF NOT EXISTS idx_collection_items_order
    ON media_collection_items(collection_id, position ASC);

CREATE TABLE IF NOT EXISTS media_playlists (
    id TEXT PRIMARY KEY NOT NULL,
    profile_id TEXT NOT NULL,
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    media_domain TEXT NOT NULL DEFAULT 'mixed',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_playlists_profile
    ON media_playlists(profile_id, updated_at DESC);

CREATE TABLE IF NOT EXISTS media_playlist_items (
    id TEXT PRIMARY KEY NOT NULL,
    playlist_id TEXT NOT NULL REFERENCES media_playlists(id) ON DELETE CASCADE,
    media_id TEXT NOT NULL,
    media_kind TEXT NOT NULL DEFAULT 'media',
    position INTEGER NOT NULL,
    added_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_playlist_items_order
    ON media_playlist_items(playlist_id, position ASC);
