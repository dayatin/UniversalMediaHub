-- ============================================================================
-- Migration 0004: Per-Root & Per-Library Granular ACL Grants
-- Conforms to Subphase 1.2.2, FR-IAM-008
-- ============================================================================

CREATE TABLE IF NOT EXISTS root_acl_grants (
    grant_id TEXT PRIMARY KEY,
    root_id TEXT NOT NULL,
    principal_type TEXT NOT NULL CHECK(principal_type IN ('account', 'role')),
    principal_id TEXT NOT NULL,
    permission TEXT NOT NULL CHECK(permission IN ('none', 'read_only', 'read_write')),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    UNIQUE(root_id, principal_type, principal_id)
);

CREATE INDEX IF NOT EXISTS idx_root_acl_root ON root_acl_grants(root_id);
CREATE INDEX IF NOT EXISTS idx_root_acl_principal ON root_acl_grants(principal_type, principal_id);
