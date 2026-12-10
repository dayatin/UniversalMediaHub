/**
 * Svelte 5 Runes Reactive Storage Studio Store.
 * Conforms to FR-STR-001, FR-STR-002, FR-STR-005, FR-STR-007, NFR-SEC-001, NFR-SEC-004.
 */

import { api } from '$lib/api/client';
import { storageApi } from '$lib/api/storage';
import { federationApi } from '$lib/api/federation';
import { wsClient } from '$lib/api/ws';
import { toast } from '$lib/stores/toast.svelte';
import type {
	EnrollRootRequest,
	StorageAnalyticsResponse,
	StorageRootProbeResult,
	StorageRootView,
	StorageTelemetrySummary,
	UpdateRootRequest
} from '$lib/types/storage';
import type {
	EnrollFederatedNodeRequest,
	FederatedNodeIdentity,
	FederatedNodeView,
	FederatedPairTokenResponse,
	RelayTunnelStatusView,
	TrustedHubRecord
} from '$lib/types/federation';

export function formatBytes(bytes: number, decimals = 1): string {
	if (bytes === 0) return '0 B';
	const k = 1024;
	const dm = decimals < 0 ? 0 : decimals;
	const sizes = ['B', 'KB', 'MB', 'GB', 'TB', 'PB', 'EB'];
	const i = Math.floor(Math.log(bytes) / Math.log(k));
	return `${parseFloat((bytes / Math.pow(k, i)).toFixed(dm))} ${sizes[i]}`;
}

class StorageStore {
	roots = $state<StorageRootView[]>([]);
	telemetry = $state<StorageTelemetrySummary | null>(null);
	analytics = $state<StorageAnalyticsResponse | null>(null);
	isLoading = $state<boolean>(false);
	isAnalyticsLoading = $state<boolean>(false);
	error = $state<string | null>(null);
	probingRoots = $state<Record<string, boolean>>({});
	probeResults = $state<Record<string, StorageRootProbeResult>>({});
	federatedNodes = $state<FederatedNodeView[]>([]);
	nodeIdentity = $state<FederatedNodeIdentity | null>(null);
	pairTokenInfo = $state<FederatedPairTokenResponse | null>(null);
	trustedHubs = $state<TrustedHubRecord[]>([]);
	relayStatus = $state<RelayTunnelStatusView | null>(null);
	isFederationLoading = $state<boolean>(false);

	totalRoots = $derived<number>(this.roots.length);
	activeRoots = $derived<StorageRootView[]>(this.roots.filter((r) => r.status === 'Active'));
	offlineRoots = $derived<StorageRootView[]>(
		this.roots.filter((r) => r.status === 'Offline' || r.status === 'Revoked')
	);
	degradedRoots = $derived<StorageRootView[]>(this.roots.filter((r) => r.status === 'Degraded'));

	totalCapacityBytes = $derived<number>(
		this.telemetry?.total_capacity_bytes ??
			this.roots.reduce((acc, r) => acc + (r.total_bytes || 0), 0)
	);

	totalUsedBytes = $derived<number>(
		this.telemetry?.total_used_bytes ??
			this.roots.reduce((acc, r) => acc + (r.used_bytes || 0), 0)
	);

	totalAvailableBytes = $derived<number>(
		this.telemetry?.total_available_bytes ??
			Math.max(0, this.totalCapacityBytes - this.totalUsedBytes)
	);

	usagePercentage = $derived<number>(
		this.totalCapacityBytes > 0 ? (this.totalUsedBytes / this.totalCapacityBytes) * 100 : 0
	);

	physicalCapacityBytes = $derived<number>(
		this.analytics?.summary.physical_total_bytes ??
			this.telemetry?.physical_capacity_bytes ??
			this.totalCapacityBytes
	);

	physicalUsedBytes = $derived<number>(
		this.analytics?.summary.physical_used_bytes ??
			this.telemetry?.physical_used_bytes ??
			this.totalUsedBytes
	);

	physicalAvailableBytes = $derived<number>(
		this.analytics?.summary.physical_available_bytes ??
			this.telemetry?.physical_available_bytes ??
			this.totalAvailableBytes
	);

	physicalUsagePercentage = $derived<number>(
		this.physicalCapacityBytes > 0
			? (this.physicalUsedBytes / this.physicalCapacityBytes) * 100
			: 0
	);

	constructor() {
		// Listen for WebSocket live storage events
		wsClient.subscribe('storage:*', (payload) => {
			this.handleStorageEvent(payload);
		});
	}

	private handleStorageEvent(payload: any) {
		if (!payload || typeof payload !== 'object') return;

		// If payload contains an updated root
		if (payload.root_id && payload.status) {
			this.roots = this.roots.map((r) => {
				if (r.root_id === payload.root_id) {
					return {
						...r,
						status: payload.status,
						used_bytes: payload.used_bytes ?? r.used_bytes,
						available_bytes: payload.available_bytes ?? r.available_bytes,
						total_bytes: payload.total_bytes ?? r.total_bytes,
						usage_percentage: payload.usage_percentage ?? r.usage_percentage,
						updated_at: Math.floor(Date.now() / 1000)
					};
				}
				return r;
			});
		}

		// If payload contains telemetry updates
		if (payload.total_capacity_bytes !== undefined) {
			this.telemetry = payload as StorageTelemetrySummary;
		}
	}

	public async refresh(): Promise<void> {
		if (!api.getAccessToken()) {
			this.roots = [];
			this.telemetry = null;
			this.error = null;
			return;
		}
		this.isLoading = true;
		this.error = null;
		try {
			const [roots, telemetry] = await Promise.all([
				storageApi.listRoots(),
				storageApi.getTelemetry().catch(() => null)
			]);
			this.roots = roots;
			if (telemetry) {
				this.telemetry = telemetry;
			}
		} catch (err: any) {
			if (err?.status === 401) {
				this.roots = [];
				this.telemetry = null;
				return;
			}
			this.error = err.message || 'Failed to load storage studio data';
			throw err;
		} finally {
			this.isLoading = false;
		}
	}

	public async enrollRoot(data: EnrollRootRequest): Promise<StorageRootView> {
		this.isLoading = true;
		this.error = null;
		try {
			const newRoot = await storageApi.enrollRoot(data);
			this.roots = [...this.roots, newRoot];
			toast.success('Storage Root Enrolled', `Enrolled "${newRoot.name}" successfully`);
			await this.refreshTelemetry();
			return newRoot;
		} catch (err: any) {
			const message = err.message || 'Failed to enroll storage root';
			this.error = message;
			toast.danger('Enrollment Failed', message);
			throw err;
		} finally {
			this.isLoading = false;
		}
	}

	public async updateRoot(rootId: string, data: UpdateRootRequest): Promise<StorageRootView> {
		this.isLoading = true;
		this.error = null;
		try {
			const updated = await storageApi.updateRoot(rootId, data);
			this.roots = this.roots.map((r) => (r.root_id === rootId ? updated : r));
			toast.success('Storage Root Updated', `Updated "${updated.name}" settings`);
			await this.refreshTelemetry();
			return updated;
		} catch (err: any) {
			const message = err.message || 'Failed to update storage root';
			this.error = message;
			toast.danger('Update Failed', message);
			throw err;
		} finally {
			this.isLoading = false;
		}
	}

	public async unmountRoot(rootId: string): Promise<void> {
		this.isLoading = true;
		this.error = null;
		try {
			const target = this.roots.find((r) => r.root_id === rootId);
			await storageApi.unmountRoot(rootId);
			this.roots = this.roots.filter((r) => r.root_id !== rootId);
			delete this.probeResults[rootId];
			toast.info('Storage Root Unmounted', `Unmounted "${target?.name ?? rootId}"`);
			await this.refreshTelemetry();
		} catch (err: any) {
			const message = err.message || 'Failed to unmount storage root';
			this.error = message;
			toast.danger('Unmount Failed', message);
			throw err;
		} finally {
			this.isLoading = false;
		}
	}

	public async probeRoot(rootId: string): Promise<StorageRootProbeResult> {
		this.probingRoots[rootId] = true;
		try {
			const result = await storageApi.probeRoot(rootId);
			this.probeResults[rootId] = result;

			// Update the root in state with fresh capacity and status
			this.roots = this.roots.map((r) => {
				if (r.root_id === rootId) {
					return {
						...r,
						status: result.status,
						used_bytes: result.used_bytes,
						available_bytes: result.available_bytes,
						total_bytes: result.total_bytes,
						usage_percentage:
							result.total_bytes > 0 ? (result.used_bytes / result.total_bytes) * 100 : 0,
						updated_at: Math.floor(Date.now() / 1000)
					};
				}
				return r;
			});

			if (result.accessible) {
				toast.success(
					'Health Probe Succeeded',
					`Root is online (${result.latency_ms.toFixed(1)}ms): ${result.message}`
				);
			} else {
				toast.warning(
					'Health Probe Alert',
					`Root status is ${result.status}: ${result.message}`
				);
			}

			await this.refreshTelemetry();
			return result;
		} catch (err: any) {
			const message = err.message || 'Probe request failed';
			toast.danger('Probe Failed', message);
			throw err;
		} finally {
			this.probingRoots[rootId] = false;
		}
	}

	public async refreshAnalytics(forceRefresh = true): Promise<StorageAnalyticsResponse | null> {
		if (!api.getAccessToken()) {
			this.analytics = null;
			return null;
		}
		this.isAnalyticsLoading = true;
		try {
			const res = await storageApi.getAnalytics(forceRefresh);
			this.analytics = res;
			return res;
		} catch (err: any) {
			if (err?.status === 401) {
				this.analytics = null;
				return null;
			}
			toast.danger('Analytics Error', err?.message || 'Failed to compute storage analytics');
			throw err;
		} finally {
			this.isAnalyticsLoading = false;
		}
	}

	private async refreshTelemetry() {
		try {
			this.telemetry = await storageApi.getTelemetry();
		} catch {
			// Telemetry calculation best-effort
		}
	}

	public async refreshFederation(isAdmin = false): Promise<void> {
		if (!api.getAccessToken()) {
			this.federatedNodes = [];
			return;
		}
		this.isFederationLoading = true;
		try {
			const [nodes, ident, relay] = await Promise.all([
				federationApi.listNodes().catch(() => []),
				federationApi.getIdentity().catch(() => null),
				federationApi.getRelayStatus().catch(() => null)
			]);
			this.federatedNodes = nodes;
			if (ident) this.nodeIdentity = ident;
			if (relay) this.relayStatus = relay;
			if (isAdmin) {
				const [tok, hubs] = await Promise.all([
					federationApi.getOrRotatePairToken(false).catch(() => null),
					federationApi.listTrustedHubs().catch(() => [])
				]);
				if (tok) this.pairTokenInfo = tok;
				this.trustedHubs = hubs;
			}
		} finally {
			this.isFederationLoading = false;
		}
	}

	public async rotatePairToken(): Promise<FederatedPairTokenResponse> {
		const res = await federationApi.getOrRotatePairToken(true);
		this.pairTokenInfo = res;
		toast.info('Pair Token Rotated', 'Generated a fresh node pairing secret');
		return res;
	}

	public async enrollFederatedNode(payload: EnrollFederatedNodeRequest): Promise<FederatedNodeView> {
		this.isFederationLoading = true;
		try {
			const node = await federationApi.enrollNode(payload);
			this.federatedNodes = [...this.federatedNodes.filter((n) => n.node_id !== node.node_id), node];
			toast.success('Remote Node Connected', `Paired "${node.node_name}" (${node.shared_roots_count} root(s))`);
			await this.refresh();
			return node;
		} catch (err: any) {
			toast.danger('Federation Failed', err?.message || 'Unable to enroll remote node');
			throw err;
		} finally {
			this.isFederationLoading = false;
		}
	}

	public async syncFederatedNode(nodeId: string): Promise<FederatedNodeView> {
		this.isFederationLoading = true;
		try {
			const node = await federationApi.syncNode(nodeId);
			this.federatedNodes = this.federatedNodes.map((n) => (n.node_id === nodeId ? node : n));
			if (node.is_online) {
				toast.success('Node Synchronized', `"${node.node_name}" online (${node.media_items_count} media items)`);
			} else {
				toast.warning('Node Offline', `"${node.node_name}" is currently unreachable; cached catalog preserved`);
			}
			await this.refresh();
			return node;
		} finally {
			this.isFederationLoading = false;
		}
	}

	public async revokeFederatedNode(nodeId: string): Promise<void> {
		await federationApi.revokeNode(nodeId);
		this.federatedNodes = this.federatedNodes.filter((n) => n.node_id !== nodeId);
		toast.info('Node Revoked', 'Unilaterally disconnected remote node and removed virtual roots');
		await this.refresh();
	}

	public async revokeTrustedHub(hubId: string): Promise<void> {
		await federationApi.revokeTrustedHub(hubId);
		this.trustedHubs = this.trustedHubs.map((h) => (h.hub_id === hubId ? { ...h, status: 'revoked' } : h));
		toast.info('Hub Revoked', 'Revoked outbound read access for Primary Hub');
	}
}

export const storage = new StorageStore();
