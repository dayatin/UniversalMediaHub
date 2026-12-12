import { describe, it, expect, vi, beforeEach } from 'vitest';
import { storage, formatBytes } from '../src/lib/stores/storage.svelte';
import { storageApi } from '../src/lib/api/storage';
import { api } from '../src/lib/api/client';
import storageStudioRaw from '../src/lib/components/storage/StorageStudio.svelte?raw';
import type { StorageRootProbeResult, StorageRootView, StorageTelemetrySummary } from '../src/lib/types/storage';

describe('formatBytes helper utility', () => {
	it('formats byte thresholds into human-readable units', () => {
		expect(formatBytes(0)).toBe('0 B');
		expect(formatBytes(512)).toBe('512 B');
		expect(formatBytes(1024)).toBe('1 KB');
		expect(formatBytes(1024 * 1024)).toBe('1 MB');
		expect(formatBytes(1024 * 1024 * 1024)).toBe('1 GB');
		expect(formatBytes(1024 * 1024 * 1024 * 1024)).toBe('1 TB');
		expect(formatBytes(1.5 * 1024 * 1024 * 1024)).toBe('1.5 GB');
	});
});

describe('StorageApi HTTP client contracts', () => {
	beforeEach(() => {
		api.setTokens({ accessToken: 'mock_token', refreshToken: 'mock_refresh' });
	});

	it('calls GET /api/v1/storage/roots', async () => {
		const mockRoots: StorageRootView[] = [
			{
				root_id: 'root-1',
				name: 'Media Vault',
				host_device_id: 'dev-1',
				canonical_host_path: 'D:\\Media',
				storage_class: 'LocalDisk',
				access_mode: 'ReadWrite',
				status: 'Active',
				quota_bytes: null,
				used_bytes: 200 * 1024 * 1024 * 1024,
				available_bytes: 800 * 1024 * 1024 * 1024,
				total_bytes: 1000 * 1024 * 1024 * 1024,
				usage_percentage: 20.0,
				versioning_enabled: true,
				created_at: 1700000000,
				updated_at: 1700000000
			}
		];

		const fetchMock = vi.fn().mockResolvedValue({
			ok: true,
			status: 200,
			json: async () => mockRoots
		});
		vi.stubGlobal('fetch', fetchMock);

		const result = await storageApi.listRoots();
		expect(fetchMock).toHaveBeenCalledTimes(1);
		expect(fetchMock.mock.calls[0][0]).toBe('/api/v1/storage/roots');
		expect(result).toEqual(mockRoots);
	});

	it('calls POST /api/v1/storage/roots with enrollment payload', async () => {
		const newRoot: StorageRootView = {
			root_id: 'root-2',
			name: 'NVMe Fast Scratch',
			host_device_id: 'dev-1',
			canonical_host_path: 'E:\\Scratch',
			storage_class: 'FastNvme',
			access_mode: 'ReadWrite',
			status: 'Active',
			quota_bytes: 500 * 1024 * 1024 * 1024,
			used_bytes: 0,
			available_bytes: 500 * 1024 * 1024 * 1024,
			total_bytes: 500 * 1024 * 1024 * 1024,
			usage_percentage: 0.0,
			versioning_enabled: false,
			created_at: 1700000100,
			updated_at: 1700000100
		};

		const fetchMock = vi.fn().mockResolvedValue({
			ok: true,
			status: 201,
			json: async () => newRoot
		});
		vi.stubGlobal('fetch', fetchMock);

		const result = await storageApi.enrollRoot({
			name: 'NVMe Fast Scratch',
			path: 'E:\\Scratch',
			storage_class: 'FastNvme',
			access_mode: 'ReadWrite',
			quota_bytes: 500 * 1024 * 1024 * 1024,
			versioning_enabled: false
		});

		expect(fetchMock).toHaveBeenCalledTimes(1);
		const [url, options] = fetchMock.mock.calls[0];
		expect(url).toBe('/api/v1/storage/roots');
		expect(options.method).toBe('POST');
		expect(JSON.parse(options.body).name).toBe('NVMe Fast Scratch');
		expect(result).toEqual(newRoot);
	});

	it('calls PUT /api/v1/storage/roots/:id with update payload', async () => {
		const updatedRoot: StorageRootView = {
			root_id: 'root-1',
			name: 'Media Vault Renamed',
			host_device_id: 'dev-1',
			canonical_host_path: 'D:\\Media',
			storage_class: 'LocalDisk',
			access_mode: 'ReadOnly',
			status: 'ReadOnlyLocked',
			quota_bytes: null,
			used_bytes: 200 * 1024 * 1024 * 1024,
			available_bytes: 800 * 1024 * 1024 * 1024,
			total_bytes: 1000 * 1024 * 1024 * 1024,
			usage_percentage: 20.0,
			versioning_enabled: true,
			created_at: 1700000000,
			updated_at: 1700000200
		};

		const fetchMock = vi.fn().mockResolvedValue({
			ok: true,
			status: 200,
			json: async () => updatedRoot
		});
		vi.stubGlobal('fetch', fetchMock);

		const result = await storageApi.updateRoot('root-1', {
			name: 'Media Vault Renamed',
			access_mode: 'ReadOnly',
			status: 'ReadOnlyLocked'
		});

		expect(fetchMock).toHaveBeenCalledTimes(1);
		const [url, options] = fetchMock.mock.calls[0];
		expect(url).toBe('/api/v1/storage/roots/root-1');
		expect(options.method).toBe('PUT');
		expect(result.name).toBe('Media Vault Renamed');
		expect(result.access_mode).toBe('ReadOnly');
	});

	it('calls DELETE /api/v1/storage/roots/:id for unmounting', async () => {
		const fetchMock = vi.fn().mockResolvedValue({
			ok: true,
			status: 200,
			json: async () => ({ unmounted: true, root_id: 'root-1', message: 'Unmounted successfully' })
		});
		vi.stubGlobal('fetch', fetchMock);

		const result = await storageApi.unmountRoot('root-1');
		expect(fetchMock).toHaveBeenCalledTimes(1);
		const [url, options] = fetchMock.mock.calls[0];
		expect(url).toBe('/api/v1/storage/roots/root-1');
		expect(options.method).toBe('DELETE');
		expect(result.unmounted).toBe(true);
	});

	it('calls POST /api/v1/storage/roots/:id/probe and returns probe diagnostics', async () => {
		const probeResult: StorageRootProbeResult = {
			root_id: 'root-1',
			accessible: true,
			status: 'Active',
			used_bytes: 250 * 1024 * 1024 * 1024,
			available_bytes: 750 * 1024 * 1024 * 1024,
			total_bytes: 1000 * 1024 * 1024 * 1024,
			latency_ms: 1.45,
			message: 'Storage root is online and accessible'
		};

		const fetchMock = vi.fn().mockResolvedValue({
			ok: true,
			status: 200,
			json: async () => probeResult
		});
		vi.stubGlobal('fetch', fetchMock);

		const result = await storageApi.probeRoot('root-1');
		expect(fetchMock).toHaveBeenCalledTimes(1);
		const [url, options] = fetchMock.mock.calls[0];
		expect(url).toBe('/api/v1/storage/roots/root-1/probe');
		expect(options.method).toBe('POST');
		expect(result.accessible).toBe(true);
		expect(result.latency_ms).toBe(1.45);
	});

	it('calls GET /api/v1/storage/telemetry', async () => {
		const summary: StorageTelemetrySummary = {
			total_roots: 3,
			active_roots: 2,
			offline_roots: 1,
			degraded_roots: 0,
			read_only_roots: 1,
			total_capacity_bytes: 3000 * 1024 * 1024 * 1024,
			total_used_bytes: 1000 * 1024 * 1024 * 1024,
			total_available_bytes: 2000 * 1024 * 1024 * 1024
		};

		const fetchMock = vi.fn().mockResolvedValue({
			ok: true,
			status: 200,
			json: async () => summary
		});
		vi.stubGlobal('fetch', fetchMock);

		const result = await storageApi.getTelemetry();
		expect(fetchMock).toHaveBeenCalledTimes(1);
		expect(fetchMock.mock.calls[0][0]).toBe('/api/v1/storage/telemetry');
		expect(result.total_roots).toBe(3);
		expect(result.active_roots).toBe(2);
	});
});

describe('StorageStore (Svelte 5 Runes Reactive Store)', () => {
	beforeEach(() => {
		storage.roots = [];
		storage.telemetry = null;
		storage.probingRoots = {};
		storage.probeResults = {};
	});

	it('calculates derived metrics accurately across multiple roots', () => {
		storage.roots = [
			{
				root_id: 'r1',
				name: 'Vault A',
				host_device_id: 'dev-1',
				canonical_host_path: 'D:\\A',
				storage_class: 'LocalDisk',
				access_mode: 'ReadWrite',
				status: 'Active',
				used_bytes: 400 * 1024 * 1024 * 1024,
				available_bytes: 600 * 1024 * 1024 * 1024,
				total_bytes: 1000 * 1024 * 1024 * 1024,
				usage_percentage: 40.0,
				versioning_enabled: true,
				created_at: 1700000000,
				updated_at: 1700000000
			},
			{
				root_id: 'r2',
				name: 'Vault B (Degraded)',
				host_device_id: 'dev-1',
				canonical_host_path: 'E:\\B',
				storage_class: 'RemovableUsb',
				access_mode: 'ReadWrite',
				status: 'Degraded',
				used_bytes: 100 * 1024 * 1024 * 1024,
				available_bytes: 100 * 1024 * 1024 * 1024,
				total_bytes: 200 * 1024 * 1024 * 1024,
				usage_percentage: 50.0,
				versioning_enabled: false,
				created_at: 1700000000,
				updated_at: 1700000000
			},
			{
				root_id: 'r3',
				name: 'Vault C (Offline)',
				host_device_id: 'dev-1',
				canonical_host_path: 'F:\\C',
				storage_class: 'NetworkShare',
				access_mode: 'ReadOnly',
				status: 'Offline',
				used_bytes: 0,
				available_bytes: 0,
				total_bytes: 800 * 1024 * 1024 * 1024,
				usage_percentage: 0.0,
				versioning_enabled: false,
				created_at: 1700000000,
				updated_at: 1700000000
			}
		];

		expect(storage.totalRoots).toBe(3);
		expect(storage.activeRoots.length).toBe(1);
		expect(storage.degradedRoots.length).toBe(1);
		expect(storage.offlineRoots.length).toBe(1);

		expect(storage.totalCapacityBytes).toBe(2000 * 1024 * 1024 * 1024);
		expect(storage.totalUsedBytes).toBe(500 * 1024 * 1024 * 1024);
		expect(storage.usagePercentage).toBe(25.0);
	});

	it('updates root status and telemetry when probeRoot is called', async () => {
		const initialRoot: StorageRootView = {
			root_id: 'r1',
			name: 'Vault A',
			host_device_id: 'dev-1',
			canonical_host_path: 'D:\\A',
			storage_class: 'LocalDisk',
			access_mode: 'ReadWrite',
			status: 'Offline',
			used_bytes: 100,
			available_bytes: 900,
			total_bytes: 1000,
			usage_percentage: 10.0,
			versioning_enabled: true,
			created_at: 1700000000,
			updated_at: 1700000000
		};
		storage.roots = [initialRoot];

		const probeResult: StorageRootProbeResult = {
			root_id: 'r1',
			accessible: true,
			status: 'Active',
			used_bytes: 300,
			available_bytes: 700,
			total_bytes: 1000,
			latency_ms: 2.1,
			message: 'Disk online'
		};

		vi.spyOn(storageApi, 'probeRoot').mockResolvedValue(probeResult);
		vi.spyOn(storageApi, 'getTelemetry').mockResolvedValue({
			total_roots: 1,
			active_roots: 1,
			offline_roots: 0,
			degraded_roots: 0,
			read_only_roots: 0,
			total_capacity_bytes: 1000,
			total_used_bytes: 300,
			total_available_bytes: 700
		});

		const res = await storage.probeRoot('r1');
		expect(res.accessible).toBe(true);
		expect(storage.roots[0].status).toBe('Active');
		expect(storage.roots[0].used_bytes).toBe(300);
		expect(storage.probeResults['r1']).toEqual(probeResult);
		expect(storage.activeRoots.length).toBe(1);
	});

	it('processes live storage WebSocket event payloads', () => {
		storage.roots = [
			{
				root_id: 'r1',
				name: 'Vault A',
				host_device_id: 'dev-1',
				canonical_host_path: 'D:\\A',
				storage_class: 'LocalDisk',
				access_mode: 'ReadWrite',
				status: 'Active',
				used_bytes: 200,
				available_bytes: 800,
				total_bytes: 1000,
				usage_percentage: 20.0,
				versioning_enabled: true,
				created_at: 1700000000,
				updated_at: 1700000000
			}
		];

		// Simulate WebSocket event dispatch
		(storage as any).handleStorageEvent({
			root_id: 'r1',
			status: 'Degraded',
			used_bytes: 250,
			available_bytes: 750,
			total_bytes: 1000,
			usage_percentage: 25.0
		});

		expect(storage.roots[0].status).toBe('Degraded');
		expect(storage.roots[0].used_bytes).toBe(250);
		expect(storage.degradedRoots.length).toBe(1);
	});

	it('calls per-root ACL REST endpoints (listRootAcls, upsertRootAcl, deleteRootAcl)', async () => {
		const fetchMock = vi
			.fn()
			.mockResolvedValueOnce({
				ok: true,
				status: 200,
				json: async () => [
					{
						grant_id: 'acl_1',
						root_id: 'r1',
						principal_type: 'account',
						principal_id: 'acc_alice',
						permission: 'read_only',
						created_at: 1700000000,
						updated_at: 1700000000
					}
				]
			})
			.mockResolvedValueOnce({
				ok: true,
				status: 200,
				json: async () => ({
					grant_id: 'acl_1',
					root_id: 'r1',
					principal_type: 'account',
					principal_id: 'acc_alice',
					permission: 'read_write',
					created_at: 1700000000,
					updated_at: 1700000001
				})
			})
			.mockResolvedValueOnce({
				ok: true,
				status: 200,
				json: async () => ({ root_id: 'r1', deleted: true })
			});
		vi.stubGlobal('fetch', fetchMock);

		const grants = await storageApi.listRootAcls('r1');
		expect(grants).toHaveLength(1);
		expect(fetchMock.mock.calls[0][0]).toBe('/api/v1/storage/roots/r1/acl');

		const updated = await storageApi.upsertRootAcl('r1', {
			principal_type: 'account',
			principal_id: 'acc_alice',
			permission: 'read_write'
		});
		expect(updated.permission).toBe('read_write');
		expect(fetchMock.mock.calls[1][0]).toBe('/api/v1/storage/roots/r1/acl');

		const deleted = await storageApi.deleteRootAcl('r1', 'account', 'acc_alice');
		expect(deleted.deleted).toBe(true);
		expect(fetchMock.mock.calls[2][0]).toBe('/api/v1/storage/roots/r1/acl/account/acc_alice');
	});

	it('calls GET /api/v1/storage/analytics and POST /api/v1/storage/analytics/refresh', async () => {
		const mockAnalytics = {
			generated_at_epoch_secs: 1700001000,
			cache_hit: true,
			compute_ms: 4,
			summary: {
				total_roots: 1,
				physical_volumes_count: 1,
				physical_total_bytes: 2_000_000_000_000,
				physical_used_bytes: 500_000_000_000,
				physical_available_bytes: 1_500_000_000_000,
				tree_used_bytes: 12_000_000,
				total_files: 3,
				total_dirs: 1,
				duplicate_groups: 0,
				duplicate_files: 0,
				reclaimable_bytes: 0
			},
			physical_volumes: [],
			roots: [],
			categories: [],
			largest_files: [],
			duplicate_candidates: []
		};
		const fetchMock = vi
			.fn()
			.mockResolvedValueOnce({
				ok: true,
				status: 200,
				json: async () => mockAnalytics
			})
			.mockResolvedValueOnce({
				ok: true,
				status: 200,
				json: async () => ({ ...mockAnalytics, cache_hit: false })
			});
		vi.stubGlobal('fetch', fetchMock);

		const a1 = await storageApi.getAnalytics();
		expect(a1.cache_hit).toBe(true);
		expect(fetchMock.mock.calls[0][0]).toBe('/api/v1/storage/analytics');

		const a2 = await storageApi.refreshAnalytics();
		expect(a2.cache_hit).toBe(false);
		expect(fetchMock.mock.calls[1][0]).toBe('/api/v1/storage/analytics/refresh');
	});
});

describe('Subphase 4.1.2 Storage Studio Progressive Disclosure Drawer', () => {
	it('places StorageOnboardingGuide inside a collapsible slide-over drawer so connected drives appear first', () => {
		expect(storageStudioRaw).toContain('data-testid="storage-onboarding-drawer"');
		expect(storageStudioRaw).toContain('{#if showGuide}');
		expect(storageStudioRaw).toContain('use:focusTrap');
		expect(storageStudioRaw).not.toContain('{#if storage.roots.length === 0 || showGuide}');
	});
});
