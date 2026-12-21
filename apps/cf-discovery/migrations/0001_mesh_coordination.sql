-- Universal Media Hub (UMH) — Cloudflare D1 Zero-Knowledge Mesh Coordination Schema
-- Subphase 3.1.1 (GAP-04): Stores ONLY public cryptographic identities, revocations,
-- endpoint descriptors, and lightweight metadata event cursors.
-- ZERO file contents, media bytes, or plaintext credentials are ever stored in D1.

CREATE TABLE IF NOT EXISTS mesh_devices (
    device_id TEXT PRIMARY KEY NOT NULL,
    public_key_hex TEXT NOT NULL,
    visual_fingerprint TEXT,
    node_name TEXT NOT NULL,
    platform TEXT NOT NULL,
    endpoints_json TEXT NOT NULL,
    revoked INTEGER NOT NULL DEFAULT 0,
    last_seen_ms INTEGER NOT NULL,
    created_at_ms INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_mesh_devices_revoked ON mesh_devices(revoked, last_seen_ms);

CREATE TABLE IF NOT EXISTS mesh_metadata_cursors (
    device_id TEXT NOT NULL,
    source_id TEXT NOT NULL,
    last_event_seq INTEGER NOT NULL,
    root_digest_hex TEXT NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    PRIMARY KEY (device_id, source_id)
);

CREATE TABLE IF NOT EXISTS mesh_quota_daily (
    day_utc TEXT PRIMARY KEY NOT NULL,
    request_count INTEGER NOT NULL DEFAULT 0,
    signaling_count INTEGER NOT NULL DEFAULT 0,
    updated_at_ms INTEGER NOT NULL
);
