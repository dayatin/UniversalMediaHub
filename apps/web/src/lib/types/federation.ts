/**
 * Multi-Node Storage Federation domain models (`Subphase 5.2.1`).
 */

export type FederationPeerStatus = 'pending_verification' | 'connected_read_only' | 'revoked';

export interface FederatedNodeIdentity {
	hub_id: string;
	node_name: string;
	node_role: string;
	public_key_hex: string;
	visual_fingerprint: string;
	endpoint_url: string;
}

export interface FederatedPairTokenResponse {
	pair_token: string;
	node_id: string;
	visual_fingerprint: string;
	node_role: string;
}

export interface FederatedNodeView {
	node_id: string;
	node_name: string;
	node_role: string;
	status: FederationPeerStatus;
	is_online: boolean;
	latency_ms?: number | null;
	endpoint_url: string;
	visual_fingerprint: string;
	shared_roots_count: number;
	virtual_root_ids: string[];
	media_items_count: number;
	established_at_sec: number;
	last_seen_sec: number;
	last_sync_error?: string | null;
}

export interface EnrollFederatedNodeRequest {
	endpoint_url?: string;
	pair_token?: string;
	node_name?: string;
	hub_endpoint_url?: string;
	allowed_root_ids?: string[];
}

export interface TrustedHubRecord {
	hub_id: string;
	hub_name: string;
	hub_public_key_hex: string;
	hub_endpoint_url: string;
	status: FederationPeerStatus;
	allowed_root_ids: string[];
	established_at_sec: number;
	last_sync_sec: number;
}

export interface RelayTunnelStatusView {
	enabled: boolean;
	connected: boolean;
	relay_url?: string | null;
	control_addr?: string | null;
	data_addr?: string | null;
	host_device_id: string;
	host_signing_public_hex: string;
	visual_fingerprint: string;
	active_tunnels: number;
	total_tunnels_served: number;
	bytes_forwarded: number;
	last_heartbeat_sec: number;
	last_error?: string | null;
}

export interface MintRelayTicketResult {
	ticket: unknown;
	host_signing_public_hex: string;
	relay_data_addr?: string | null;
}
