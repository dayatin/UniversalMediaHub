-- Subphase 5.2.1: Multi-Node Storage Federation Persistence (nodes + outbound trusted hubs)

CREATE TABLE IF NOT EXISTS federated_nodes (
    node_id TEXT PRIMARY KEY NOT NULL,
    node_name TEXT NOT NULL,
    node_role TEXT NOT NULL,
    public_key_hex TEXT NOT NULL,
    endpoint_url TEXT NOT NULL,
    status TEXT NOT NULL,
    shared_roots_json TEXT NOT NULL DEFAULT '[]',
    last_catalog_json TEXT,
    established_at_sec INTEGER NOT NULL,
    last_seen_sec INTEGER NOT NULL,
    last_sync_error TEXT,
    is_online INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_federated_nodes_status
    ON federated_nodes(status);

CREATE TABLE IF NOT EXISTS federated_trusted_hubs (
    hub_id TEXT PRIMARY KEY NOT NULL,
    hub_name TEXT NOT NULL,
    hub_public_key_hex TEXT NOT NULL,
    hub_endpoint_url TEXT NOT NULL,
    status TEXT NOT NULL,
    allowed_root_ids_json TEXT NOT NULL DEFAULT '["*"]',
    established_at_sec INTEGER NOT NULL,
    last_sync_sec INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_federated_trusted_hubs_status
    ON federated_trusted_hubs(status);
