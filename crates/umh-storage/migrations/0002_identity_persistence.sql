-- Universal Media Hub (UMH) — Identity, Sessions & Device Persistence Migration
-- Migration ID: 0002_identity_persistence.sql
-- Supports Subphase 1.1.1 durable identity, sessions, revocations, and device enrollment state.

ALTER TABLE accounts ADD COLUMN mfa_enabled INTEGER NOT NULL DEFAULT 0 CHECK(mfa_enabled IN (0, 1));
ALTER TABLE profiles ADD COLUMN content_rating_ceiling TEXT;
ALTER TABLE devices ADD COLUMN granted_root_ids TEXT NOT NULL DEFAULT '[]';

-- ---------------------------------------------------------------------------
-- 14. Active Refresh Sessions (FR-IAM-009, NFR-SEC-003)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS auth_sessions (
    session_id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL REFERENCES accounts(account_id) ON DELETE CASCADE,
    profile_id TEXT,
    device_id TEXT NOT NULL,
    role TEXT NOT NULL CHECK(role IN ('SuperAdmin', 'Admin', 'Member', 'Guest')),
    current_refresh_token_hash BLOB NOT NULL,
    historical_refresh_hashes_json TEXT NOT NULL DEFAULT '[]',
    generation INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    last_active_at INTEGER NOT NULL,
    refresh_expires_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_auth_sessions_account ON auth_sessions(account_id);
CREATE INDEX IF NOT EXISTS idx_auth_sessions_device ON auth_sessions(device_id);

-- ---------------------------------------------------------------------------
-- 15. Durable Revocation Index (FR-IAM-006, NFR-SEC-003)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS auth_revocations (
    kind TEXT NOT NULL CHECK(kind IN ('session', 'device', 'account')),
    target_id TEXT NOT NULL,
    revoked_at INTEGER NOT NULL,
    PRIMARY KEY (kind, target_id)
);

CREATE INDEX IF NOT EXISTS idx_auth_revocations_kind ON auth_revocations(kind);
