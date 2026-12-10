import { beforeEach, describe, expect, it, vi } from 'vitest';
import { api } from '../src/lib/api/client';
import { federationApi } from '../src/lib/api/federation';
import type {
	FederatedNodeIdentity,
	FederatedNodeView,
	FederatedPairTokenResponse,
	MintRelayTicketResult,
	RelayTunnelStatusView,
	TrustedHubRecord
} from '../src/lib/types/federation';
import type { StorageRootView } from '../src/lib/types/storage';

describe('Federation API client & remote StorageRootView contracts', () => {
	beforeEach(() => {
		api.setTokens({ accessToken: 'mock_token', refreshToken: 'mock_refresh' });
	});

	it('fetches local node federation identity via GET /api/v1/federation/identity', async () => {
		const mockIdentity: FederatedNodeIdentity = {
			hub_id: 'hub_primary_01',
			node_name: 'MainHub',
			node_role: 'PrimaryHub',
			public_key_hex: 'abcd1234',
			visual_fingerprint: 'AB12-CD34-EF56',
			endpoint_url: 'http://127.0.0.1:8080'
		};

		const fetchMock = vi.fn().mockResolvedValue({
			ok: true,
			status: 200,
			json: async () => mockIdentity
		});
		vi.stubGlobal('fetch', fetchMock);

		const res = await federationApi.getIdentity();
		expect(fetchMock).toHaveBeenCalledTimes(1);
		expect(fetchMock.mock.calls[0][0]).toBe('/api/v1/federation/identity');
		expect(res.node_role).toBe('PrimaryHub');
		expect(res.visual_fingerprint).toBe('AB12-CD34-EF56');
	});

	it('generates or rotates node pair token via POST /api/v1/federation/pair-token', async () => {
		const mockToken: FederatedPairTokenResponse = {
			pair_token: 'fed_tok_9988',
			node_id: 'node_nas_01',
			visual_fingerprint: '1122-3344',
			node_role: 'StorageNode'
		};

		const fetchMock = vi.fn().mockResolvedValue({
			ok: true,
			status: 200,
			json: async () => mockToken
		});
		vi.stubGlobal('fetch', fetchMock);

		const res = await federationApi.getOrRotatePairToken(true);
		expect(fetchMock.mock.calls[0][0]).toBe('/api/v1/federation/pair-token');
		expect(fetchMock.mock.calls[0][1].method).toBe('POST');
		expect(JSON.parse(fetchMock.mock.calls[0][1].body)).toEqual({ rotate: true });
		expect(res.pair_token).toBe('fed_tok_9988');
	});

	it('enrolls, syncs, and revokes a remote StorageNode', async () => {
		const mockNode: FederatedNodeView = {
			node_id: 'node_vault_01',
			node_name: 'VaultNode-NAS',
			node_role: 'StorageNode',
			status: 'connected_read_only',
			is_online: true,
			latency_ms: 4,
			endpoint_url: 'http://127.0.0.1:18522',
			visual_fingerprint: 'AA11-BB22',
			shared_roots_count: 1,
			virtual_root_ids: ['fed__node_vault_01__root_media'],
			media_items_count: 12,
			established_at_sec: 1700000000,
			last_seen_sec: 1700000010,
			last_sync_error: null
		};

		const fetchMock = vi
			.fn()
			.mockResolvedValueOnce({ ok: true, status: 201, json: async () => mockNode })
			.mockResolvedValueOnce({ ok: true, status: 200, json: async () => mockNode })
			.mockResolvedValueOnce({
				ok: true,
				status: 200,
				json: async () => ({ revoked: true, node_id: 'node_vault_01' })
			});
		vi.stubGlobal('fetch', fetchMock);

		const enrolled = await federationApi.enrollNode({
			endpoint_url: 'http://127.0.0.1:18522',
			pair_token: 'secret_pair_token',
			node_name: 'VaultNode-NAS'
		});
		expect(enrolled.is_online).toBe(true);
		expect(enrolled.status).toBe('connected_read_only');

		const synced = await federationApi.syncNode('node_vault_01');
		expect(fetchMock.mock.calls[1][0]).toBe('/api/v1/federation/nodes/node_vault_01/sync');
		expect(synced.media_items_count).toBe(12);

		const revoked = await federationApi.revokeNode('node_vault_01');
		expect(fetchMock.mock.calls[2][0]).toBe('/api/v1/federation/nodes/node_vault_01');
		expect(fetchMock.mock.calls[2][1].method).toBe('DELETE');
		expect(revoked.revoked).toBe(true);
	});

	it('manages invitation/join & trusted hub revocation on StorageNodes', async () => {
		const mockTrusted: TrustedHubRecord = {
			hub_id: 'hub_primary_01',
			hub_name: 'MainHub',
			hub_public_key_hex: 'ff00ee11',
			hub_endpoint_url: 'http://127.0.0.1:18521',
			status: 'connected_read_only',
			allowed_root_ids: [],
			established_at_sec: 1700000000,
			last_sync_sec: 1700000020
		};

		const fetchMock = vi
			.fn()
			.mockResolvedValueOnce({
				ok: true,
				status: 200,
				json: async () => ({ joined: true, hub_confirmed: true, trusted_hub: mockTrusted })
			})
			.mockResolvedValueOnce({ ok: true, status: 200, json: async () => [mockTrusted] })
			.mockResolvedValueOnce({
				ok: true,
				status: 200,
				json: async () => ({ revoked: true, hub_id: 'hub_primary_01' })
			});
		vi.stubGlobal('fetch', fetchMock);

		const joinRes = await federationApi.joinPrimaryHub({ token: 'invite_v1' });
		expect(joinRes.joined).toBe(true);
		expect(joinRes.hub_confirmed).toBe(true);

		const hubs = await federationApi.listTrustedHubs();
		expect(hubs).toHaveLength(1);
		expect(hubs[0].hub_name).toBe('MainHub');

		const revoked = await federationApi.revokeTrustedHub('hub_primary_01');
		expect(revoked.revoked).toBe(true);
	});

	it('supports remote federated metadata fields on StorageRootView', () => {
		const remoteRoot: StorageRootView = {
			root_id: 'fed__node_vault_01__root_1',
			name: 'VaultNode Movies',
			host_device_id: 'dev-vault',
			canonical_host_path: 'fed://node_vault_01/D:\\Movies',
			storage_class: 'NetworkShare',
			access_mode: 'ReadOnly',
			status: 'Active',
			quota_bytes: null,
			used_bytes: 500_000_000,
			available_bytes: 1_500_000_000,
			total_bytes: 2_000_000_000,
			usage_percentage: 25,
			versioning_enabled: false,
			created_at: 1700000000,
			updated_at: 1700000010,
			node_id: 'node_vault_01',
			node_name: 'VaultNode-NAS',
			is_remote: true
		};

		expect(remoteRoot.is_remote).toBe(true);
		expect(remoteRoot.node_name).toBe('VaultNode-NAS');
		expect(remoteRoot.access_mode).toBe('ReadOnly');
	});

	it('fetches relay tunnel status and mints single-use admission tickets', async () => {
		const mockStatus: RelayTunnelStatusView = {
			enabled: true,
			connected: true,
			relay_url: 'umh-relay://127.0.0.1:9090',
			control_addr: '127.0.0.1:9090',
			data_addr: '127.0.0.1:9091',
			host_device_id: 'dev_main',
			host_signing_public_hex: 'aa'.repeat(32),
			visual_fingerprint: 'AA11-BB22',
			active_tunnels: 1,
			total_tunnels_served: 4,
			bytes_forwarded: 65536,
			last_heartbeat_sec: 1700000050,
			last_error: null
		};
		const mockTicket: MintRelayTicketResult = {
			ticket: { ticket_id: [1, 2, 3], expires_at: 1700000350 },
			host_signing_public_hex: 'aa'.repeat(32),
			relay_data_addr: '127.0.0.1:9091'
		};

		const fetchMock = vi
			.fn()
			.mockResolvedValueOnce({ ok: true, status: 200, json: async () => mockStatus })
			.mockResolvedValueOnce({ ok: true, status: 201, json: async () => mockTicket });
		vi.stubGlobal('fetch', fetchMock);

		const st = await federationApi.getRelayStatus();
		expect(fetchMock.mock.calls[0][0]).toBe('/api/v1/relay/status');
		expect(st.connected).toBe(true);
		expect(st.total_tunnels_served).toBe(4);

		const tk = await federationApi.mintRelayTicket();
		expect(fetchMock.mock.calls[1][0]).toBe('/api/v1/relay/tickets');
		expect(tk.relay_data_addr).toBe('127.0.0.1:9091');
	});
});
