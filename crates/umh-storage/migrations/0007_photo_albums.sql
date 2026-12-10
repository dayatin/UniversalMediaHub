-- Subphase 4.1.2: User Photo Albums with profile-scoped ownership and ordering

CREATE TABLE IF NOT EXISTS photo_albums (
    id TEXT PRIMARY KEY NOT NULL,
    profile_id TEXT NOT NULL,
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    cover_photo_id TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_photo_albums_profile
    ON photo_albums(profile_id, updated_at DESC);

CREATE TABLE IF NOT EXISTS photo_album_items (
    album_id TEXT NOT NULL REFERENCES photo_albums(id) ON DELETE CASCADE,
    photo_id TEXT NOT NULL,
    position INTEGER NOT NULL,
    added_at TEXT NOT NULL,
    PRIMARY KEY (album_id, photo_id)
);

CREATE INDEX IF NOT EXISTS idx_photo_album_items_order
    ON photo_album_items(album_id, position ASC);
