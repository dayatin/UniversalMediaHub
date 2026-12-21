-- Universal Media Hub (UMH) — Distributed Device Mesh Metadata Schema (`Subphase 3.1.2`, `GAP-05`, `FR-META-001`)
-- Additive migration `0011`: Strictly separates:
--   1. physical_devices
--   2. storage_nodes
--   3. storage_sources
--   4. logical_libraries
--   5. logical_files (immutable logical_file_id — NEVER hash-only identity; supports tombstones)
--   6. physical_replicas (multi-source byte replicas with BLAKE3 integrity & availability)
--   7. metadata_events (Ed25519-signed versioned event log for offline reconciliation)

CREATE TABLE IF NOT EXISTS physical_devices (
    device_id TEXT PRIMARY KEY NOT NULL,
    public_key_hex TEXT NOT NULL,
    visual_fingerprint TEXT,
    os_platform TEXT NOT NULL,
    display_name TEXT NOT NULL,
    capabilities_json TEXT NOT NULL DEFAULT '{}',
    revoked INTEGER NOT NULL DEFAULT 0,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS storage_nodes (
    node_id TEXT PRIMARY KEY NOT NULL,
    device_id TEXT NOT NULL REFERENCES physical_devices(device_id) ON DELETE CASCADE,
    role TEXT NOT NULL CHECK(role IN ('StandaloneNode', 'PrimaryHub', 'StorageAgent', 'Hybrid')),
    endpoints_json TEXT NOT NULL DEFAULT '{}',
    status TEXT NOT NULL CHECK(status IN ('Online', 'Offline', 'Suspended', 'Revoked')),
    last_seen_ms INTEGER NOT NULL,
    created_at_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS storage_sources (
    source_id TEXT PRIMARY KEY NOT NULL,
    node_id TEXT NOT NULL REFERENCES storage_nodes(node_id) ON DELETE CASCADE,
    legacy_root_id TEXT,
    backend_kind TEXT NOT NULL,
    name TEXT NOT NULL,
    root_uri TEXT NOT NULL,
    access_mode TEXT NOT NULL CHECK(access_mode IN ('ReadOnly', 'ReadWrite')),
    status TEXT NOT NULL CHECK(status IN (
        'Active', 'Syncing', 'Degraded', 'Suspended', 'Offline', 'ReadOnlyLocked', 'Revoked'
    )),
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_storage_sources_node ON storage_sources(node_id, status);
CREATE INDEX IF NOT EXISTS idx_storage_sources_legacy ON storage_sources(legacy_root_id);

CREATE TABLE IF NOT EXISTS logical_libraries (
    library_id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    profile_type TEXT NOT NULL CHECK(profile_type IN (
        'Movies', 'Series', 'Music', 'Photos', 'PersonalVideos', 'GeneralFiles', 'Mixed'
    )),
    acl_json TEXT NOT NULL DEFAULT '{}',
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS logical_files (
    logical_file_id TEXT PRIMARY KEY NOT NULL,
    library_id TEXT NOT NULL REFERENCES logical_libraries(library_id) ON DELETE CASCADE,
    logical_path TEXT NOT NULL,
    mime_type TEXT,
    version_clock INTEGER NOT NULL DEFAULT 1,
    hlc_timestamp TEXT NOT NULL,
    is_tombstone INTEGER NOT NULL DEFAULT 0,
    deleted_at_ms INTEGER,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_logical_files_library_path ON logical_files(library_id, logical_path);
CREATE INDEX IF NOT EXISTS idx_logical_files_tombstone ON logical_files(is_tombstone, updated_at_ms);

CREATE TABLE IF NOT EXISTS physical_replicas (
    replica_id TEXT PRIMARY KEY NOT NULL,
    logical_file_id TEXT NOT NULL REFERENCES logical_files(logical_file_id) ON DELETE CASCADE,
    source_id TEXT NOT NULL REFERENCES storage_sources(source_id) ON DELETE CASCADE,
    relative_path TEXT NOT NULL,
    size_bytes INTEGER NOT NULL,
    blake3_hash TEXT NOT NULL,
    mtime_ms INTEGER NOT NULL,
    availability TEXT NOT NULL CHECK(availability IN ('Online', 'Offline', 'Syncing', 'Corrupt', 'Deleted')),
    last_verified_ms INTEGER NOT NULL,
    UNIQUE(source_id, relative_path)
);

CREATE INDEX IF NOT EXISTS idx_physical_replicas_logical ON physical_replicas(logical_file_id, availability);
CREATE INDEX IF NOT EXISTS idx_physical_replicas_blake3 ON physical_replicas(blake3_hash);
CREATE INDEX IF NOT EXISTS idx_physical_replicas_source ON physical_replicas(source_id, availability);

CREATE TABLE IF NOT EXISTS metadata_events (
    event_id TEXT PRIMARY KEY NOT NULL,
    node_id TEXT NOT NULL,
    hlc_timestamp TEXT NOT NULL,
    logical_file_id TEXT NOT NULL,
    op TEXT NOT NULL CHECK(op IN ('Create', 'Update', 'Rename', 'Delete', 'ConflictCopy', 'AclChange')),
    payload_json TEXT NOT NULL,
    signature_hex TEXT NOT NULL,
    created_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_metadata_events_hlc ON metadata_events(hlc_timestamp, event_id);
CREATE INDEX IF NOT EXISTS idx_metadata_events_file ON metadata_events(logical_file_id, hlc_timestamp);

-- Idempotent seed & backfill for existing v1.1.0 (`0001`..`0010`) databases
INSERT OR IGNORE INTO logical_libraries (library_id, name, profile_type, acl_json, created_at_ms, updated_at_ms)
VALUES ('lib_default', 'Default Mesh Library', 'Mixed', '{}', 0, 0);

INSERT OR IGNORE INTO physical_devices (device_id, public_key_hex, visual_fingerprint, os_platform, display_name, capabilities_json, revoked, created_at_ms, updated_at_ms)
SELECT 'dev_local_migrated', '', NULL, 'local', 'Local Migrated Host', '{}', 0, 0, 0
WHERE EXISTS (SELECT 1 FROM storage_roots);

INSERT OR IGNORE INTO storage_nodes (node_id, device_id, role, endpoints_json, status, last_seen_ms, created_at_ms)
SELECT 'node_local_migrated', 'dev_local_migrated', 'PrimaryHub', '{}', 'Online', 0, 0
WHERE EXISTS (SELECT 1 FROM storage_roots);

INSERT OR IGNORE INTO storage_sources (source_id, node_id, legacy_root_id, backend_kind, name, root_uri, access_mode, status, created_at_ms, updated_at_ms)
SELECT 'src_' || root_id, 'node_local_migrated', root_id, 'local_fs', name, path, access_mode, status, 0, 0
FROM storage_roots;
