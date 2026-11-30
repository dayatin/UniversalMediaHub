-- Universal Media Hub (UMH) — Initial Database Schema Migration
-- Migration ID: 0001_initial_schema.sql
-- Conforms to ADR-002, ADR-012, FR-HOST-002, FR-HOST-003, FR-IAM-001..010, FR-STR-001..005, FR-FIL-001..004

-- ---------------------------------------------------------------------------
-- 1. Accounts & Authentication (FR-IAM-001, FR-IAM-002, FR-IAM-003)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS accounts (
    account_id TEXT PRIMARY KEY,
    username TEXT NOT NULL UNIQUE,
    password_hash TEXT NOT NULL,
    role TEXT NOT NULL CHECK(role IN ('SuperAdmin', 'Admin', 'Member', 'Guest')),
    totp_secret_enc TEXT,
    is_active INTEGER NOT NULL DEFAULT 1 CHECK(is_active IN (0, 1)),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_accounts_username ON accounts(username);
CREATE INDEX IF NOT EXISTS idx_accounts_role ON accounts(role);

-- ---------------------------------------------------------------------------
-- 2. Household Profiles (FR-IAM-001)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS profiles (
    profile_id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL REFERENCES accounts(account_id) ON DELETE CASCADE,
    profile_name TEXT NOT NULL,
    is_kids INTEGER NOT NULL DEFAULT 0 CHECK(is_kids IN (0, 1)),
    pin_hash TEXT,
    avatar_url TEXT,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_profiles_account ON profiles(account_id);

-- ---------------------------------------------------------------------------
-- 3. Device Identity & Enrolled Nodes (FR-IAM-004, FR-IAM-005)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS devices (
    device_id TEXT PRIMARY KEY,
    public_key_ed25519 TEXT NOT NULL UNIQUE,
    public_key_x25519 TEXT NOT NULL,
    visual_fingerprint TEXT NOT NULL,
    device_name TEXT NOT NULL,
    device_type TEXT NOT NULL CHECK(device_type IN ('Client', 'StorageNode', 'RelayDaemon')),
    enrolled_by_account_id TEXT REFERENCES accounts(account_id) ON DELETE SET NULL,
    enrolled_at TEXT NOT NULL,
    last_seen_at TEXT NOT NULL,
    is_revoked INTEGER NOT NULL DEFAULT 0 CHECK(is_revoked IN (0, 1))
);

CREATE INDEX IF NOT EXISTS idx_devices_pubkey ON devices(public_key_ed25519);
CREATE INDEX IF NOT EXISTS idx_devices_type ON devices(device_type);
CREATE INDEX IF NOT EXISTS idx_devices_fingerprint ON devices(visual_fingerprint);

-- ---------------------------------------------------------------------------
-- 4. Device Keystores (FR-IAM-004)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS device_keystores (
    keystore_id TEXT PRIMARY KEY,
    device_id TEXT NOT NULL UNIQUE REFERENCES devices(device_id) ON DELETE CASCADE,
    encrypted_payload BLOB NOT NULL,
    nonce BLOB NOT NULL,
    updated_at TEXT NOT NULL
);

-- ---------------------------------------------------------------------------
-- 5. Pairing Handshake Challenges (FR-IAM-005)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS pairing_challenges (
    challenge_id TEXT PRIMARY KEY,
    short_code TEXT NOT NULL UNIQUE,
    ephemeral_pubkey TEXT NOT NULL,
    visual_fingerprint TEXT NOT NULL,
    role_intent TEXT NOT NULL CHECK(role_intent IN ('Client', 'StorageNode', 'RelayDaemon')),
    created_at TEXT NOT NULL,
    expires_at TEXT NOT NULL,
    failed_attempts INTEGER NOT NULL DEFAULT 0,
    is_consumed INTEGER NOT NULL DEFAULT 0 CHECK(is_consumed IN (0, 1))
);

CREATE INDEX IF NOT EXISTS idx_pairing_short_code ON pairing_challenges(short_code);
CREATE INDEX IF NOT EXISTS idx_pairing_expires ON pairing_challenges(expires_at);

-- ---------------------------------------------------------------------------
-- 6. Storage Roots & Catalog (FR-STR-001, FR-STR-002, FR-STR-003)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS storage_roots (
    root_id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    path TEXT NOT NULL UNIQUE,
    storage_class TEXT NOT NULL CHECK(storage_class IN (
        'FastNvme', 'LocalDisk', 'RemovableUsb', 'NetworkShare', 'OpticalMedia', 'EphemeralScratch'
    )),
    access_mode TEXT NOT NULL CHECK(access_mode IN ('ReadOnly', 'ReadWrite')),
    status TEXT NOT NULL CHECK(status IN (
        'Active', 'Syncing', 'Degraded', 'Suspended', 'Offline', 'ReadOnlyLocked', 'Revoked'
    )),
    total_bytes INTEGER,
    used_bytes INTEGER,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_storage_roots_status ON storage_roots(status);

-- ---------------------------------------------------------------------------
-- 7. Two-Tier Storage Permissions (FR-IAM-006, FR-IAM-007)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS storage_permissions (
    permission_id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL REFERENCES accounts(account_id) ON DELETE CASCADE,
    root_id TEXT NOT NULL REFERENCES storage_roots(root_id) ON DELETE CASCADE,
    access_level TEXT NOT NULL CHECK(access_level IN ('Read', 'ReadWrite', 'Admin')),
    created_at TEXT NOT NULL,
    UNIQUE(account_id, root_id)
);

CREATE INDEX IF NOT EXISTS idx_storage_permissions_account ON storage_permissions(account_id);
CREATE INDEX IF NOT EXISTS idx_storage_permissions_root ON storage_permissions(root_id);

-- ---------------------------------------------------------------------------
-- 8. Content-Addressed Blob Deduplication (FR-FIL-003, FEASIBILITY-0.2.8)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS file_blobs (
    blob_id TEXT PRIMARY KEY,
    file_size INTEGER NOT NULL,
    sample_blake3 BLOB NOT NULL,
    full_blake3 BLOB NOT NULL,
    first_seen_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_file_blobs_lookup ON file_blobs(file_size, sample_blake3);

-- ---------------------------------------------------------------------------
-- 9. Universal Virtual Filesystem File Catalog (FR-FIL-001, FR-FIL-004)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS files (
    file_id TEXT PRIMARY KEY,
    storage_root_id TEXT NOT NULL REFERENCES storage_roots(root_id) ON DELETE CASCADE,
    relative_path TEXT NOT NULL,
    filename TEXT NOT NULL,
    blob_id TEXT REFERENCES file_blobs(blob_id) ON DELETE SET NULL,
    file_size INTEGER NOT NULL,
    mime_type TEXT,
    mtime INTEGER NOT NULL,
    is_directory INTEGER NOT NULL DEFAULT 0 CHECK(is_directory IN (0, 1)),
    is_deleted INTEGER NOT NULL DEFAULT 0 CHECK(is_deleted IN (0, 1)),
    indexed_at TEXT NOT NULL,
    UNIQUE(storage_root_id, relative_path)
);

CREATE INDEX IF NOT EXISTS idx_files_parent ON files(storage_root_id, is_directory, is_deleted);
CREATE INDEX IF NOT EXISTS idx_files_blob ON files(blob_id);
CREATE INDEX IF NOT EXISTS idx_files_filename ON files(filename);

-- ---------------------------------------------------------------------------
-- 10. SQLite FTS5 Full-Text & Trigram Search Indices (FR-FIL-002, NFR-PERF-002)
-- ---------------------------------------------------------------------------
CREATE VIRTUAL TABLE IF NOT EXISTS file_search_index USING fts5(
    file_id UNINDEXED,
    storage_root_id UNINDEXED,
    relative_path,
    filename,
    title,
    artist,
    album,
    genre,
    content_tags,
    tokenize = 'unicode61 remove_diacritics 2'
);

CREATE VIRTUAL TABLE IF NOT EXISTS file_trigram_index USING fts5(
    file_id UNINDEXED,
    filename,
    title,
    tokenize = 'trigram'
);

-- ---------------------------------------------------------------------------
-- 11. Media Library Metadata & Track Index (FR-MED-001, FR-MED-002)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS media_items (
    media_id TEXT PRIMARY KEY,
    file_id TEXT NOT NULL UNIQUE REFERENCES files(file_id) ON DELETE CASCADE,
    media_type TEXT NOT NULL CHECK(media_type IN ('Movie', 'Episode', 'Track', 'Photo', 'Book')),
    title TEXT NOT NULL,
    sort_title TEXT,
    original_title TEXT,
    release_year INTEGER,
    duration_secs INTEGER,
    overview TEXT,
    poster_path TEXT,
    backdrop_path TEXT,
    metadata_json TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_media_type ON media_items(media_type);
CREATE INDEX IF NOT EXISTS idx_media_year ON media_items(release_year);

-- ---------------------------------------------------------------------------
-- 12. Playback Watch History & Resumption State (FR-MED-008)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS watch_history (
    history_id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES profiles(profile_id) ON DELETE CASCADE,
    media_id TEXT NOT NULL REFERENCES media_items(media_id) ON DELETE CASCADE,
    position_secs INTEGER NOT NULL DEFAULT 0,
    duration_secs INTEGER NOT NULL,
    is_completed INTEGER NOT NULL DEFAULT 0 CHECK(is_completed IN (0, 1)),
    last_watched_at TEXT NOT NULL,
    UNIQUE(profile_id, media_id)
);

CREATE INDEX IF NOT EXISTS idx_watch_history_profile ON watch_history(profile_id, last_watched_at);

-- ---------------------------------------------------------------------------
-- 13. Cryptographic BLAKE3 Audit Log (FR-IAM-010, ADR-012)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS audit_logs (
    log_id TEXT PRIMARY KEY,
    sequence_number INTEGER NOT NULL UNIQUE,
    timestamp_ns INTEGER NOT NULL,
    event_type TEXT NOT NULL,
    actor_id TEXT NOT NULL,
    target_id TEXT,
    details_json TEXT NOT NULL,
    prev_hash BLOB NOT NULL,
    record_hash BLOB NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_audit_sequence ON audit_logs(sequence_number);
CREATE INDEX IF NOT EXISTS idx_audit_event ON audit_logs(event_type);
CREATE INDEX IF NOT EXISTS idx_audit_actor ON audit_logs(actor_id);
