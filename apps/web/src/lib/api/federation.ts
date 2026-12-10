/**
 * Multi-Node Federation REST Client (`Subphase 5.2.1`).
 */

import { api } from './client';
import type {
	EnrollFederatedNodeRequest,
	FederatedNodeIdentity,
	FederatedNodeView,
	FederatedPairTokenResponse,
	MintRelayTicketResult,
	RelayTunnelStatusView,
	TrustedHubRecord
} from '$lib/types/federation';

export const federationApi = {
	async getIdentity(): Promise<FederatedNodeIdentity> {
		return api.get<FederatedNodeIdentity>('/api/v1/federation/identity');
	},

	async getOrRotatePairToken(rotate = false): Promise<FederatedPairTokenResponse> {
		return api.post<FederatedPairTokenResponse>('/api/v1/federation/pair-token', { rotate });
	},

	async listNodes(): Promise<FederatedNodeView[]> {
		return api.get<FederatedNodeView[]>('/api/v1/federation/nodes');
	},

	async enrollNode(payload: EnrollFederatedNodeRequest): Promise<FederatedNodeView> {
		return api.post<FederatedNodeView>('/api/v1/federation/nodes', payload);
	},

	async syncNode(nodeId: string): Promise<FederatedNodeView> {
		return api.post<FederatedNodeView>(
			`/api/v1/federation/nodes/${encodeURIComponent(nodeId)}/sync`
		);
	},

	async revokeNode(nodeId: string): Promise<{ revoked: boolean; node_id: string }> {
		return api.delete<{ revoked: boolean; node_id: string }>(
			`/api/v1/federation/nodes/${encodeURIComponent(nodeId)}`
		);
	},

	async createInvitation(hubEndpointUrl?: string): Promise<{
		invitation: unknown;
		invite_token_json: string;
	}> {
		return api.post('/api/v1/federation/invitations', {
			ttl_seconds: 3600,
			hub_endpoint_url: hubEndpointUrl || undefined
		});
	},

	async joinPrimaryHub(invitation: unknown): Promise<{
		joined: boolean;
		hub_confirmed: boolean;
		trusted_hub: TrustedHubRecord;
	}> {
		return api.post('/api/v1/federation/join', {
			invitation,
			push_to_hub: true
		});
	},

	async listTrustedHubs(): Promise<TrustedHubRecord[]> {
		return api.get<TrustedHubRecord[]>('/api/v1/federation/trusted-hubs');
	},

	async revokeTrustedHub(hubId: string): Promise<{ revoked: boolean; hub_id: string }> {
		return api.delete<{ revoked: boolean; hub_id: string }>(
			`/api/v1/federation/trusted-hubs/${encodeURIComponent(hubId)}`
		);
	},

	async getRelayStatus(): Promise<RelayTunnelStatusView> {
		return api.get<RelayTunnelStatusView>('/api/v1/relay/status');
	},

	async mintRelayTicket(clientPublicKeyHex?: string): Promise<MintRelayTicketResult> {
		return api.post<MintRelayTicketResult>('/api/v1/relay/tickets', {
			client_public_key_hex: clientPublicKeyHex || undefined
		});
	}
};
