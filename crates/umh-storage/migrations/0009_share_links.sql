-- Subphase 5.1.2: Expiring Password-Protected Share Links & Global Share Policy

CREATE TABLE IF NOT EXISTS share_links (
    share_id TEXT PRIMARY KEY NOT NULL,
    token TEXT NOT NULL UNIQUE,
    root_id TEXT NOT NULL,
    vfs_path TEXT NOT NULL,
    entry_kind TEXT NOT NULL CHECK (entry_kind IN ('file', 'folder')),
    target_name TEXT NOT NULL,
    label TEXT,
    created_by_account_id TEXT NOT NULL,
    password_hash TEXT,
    max_downloads INTEGER,
    download_count INTEGER NOT NULL DEFAULT 0,
    created_at_epoch_secs INTEGER NOT NULL,
    expires_at_epoch_secs INTEGER,
    revoked_at_epoch_secs INTEGER
);

CREATE INDEX IF NOT EXISTS idx_share_links_token ON share_links(token);
CREATE INDEX IF NOT EXISTS idx_share_links_creator ON share_links(created_by_account_id);

CREATE TABLE IF NOT EXISTS share_global_settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    public_shares_enabled INTEGER NOT NULL DEFAULT 1,
    updated_at_epoch_secs INTEGER NOT NULL
);

INSERT OR IGNORE INTO share_global_settings (id, public_shares_enabled, updated_at_epoch_secs)
VALUES (1, 1, 0);
