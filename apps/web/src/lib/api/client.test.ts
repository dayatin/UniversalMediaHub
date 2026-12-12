import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { isShortHubCode, normalizeHubApiUrl, api } from './client';

function createMemoryStorage() {
	const store = new Map<string, string>();
	return {
		getItem: (k: string) => store.get(k) ?? null,
		setItem: (k: string, v: string) => {
			store.set(k, String(v));
		},
		removeItem: (k: string) => {
			store.delete(k);
		},
		clear: () => {
			store.clear();
		}
	};
}

function mockResponse(ok: boolean, status: number, body?: unknown, contentType = 'application/json') {
	return {
		ok,
		status,
		headers: {
			get: (_name: string): string => contentType
		},
		json: async () => body
	};
}

describe('Split-Origin Cloudflare & Hub API Client', () => {
	const origWindow = globalThis.window;

	beforeEach(() => {
		api.setTokens({ accessToken: null, refreshToken: null });
		api.setBaseUrl('', false);
		(api as any).pendingHubConfirmation = null;
		(api as any).discoveryPromise = null;
	});

	afterEach(() => {
		vi.unstubAllGlobals();
		vi.stubGlobal('window', origWindow);
		(api as any).pendingHubConfirmation = null;
		(api as any).discoveryPromise = null;
	});

	it('normalizes bare domains to HTTPS, local endpoints to HTTP, and rejects unsafe schemes', () => {
		expect(normalizeHubApiUrl('api.yourdomain.com/')).toBe('https://api.yourdomain.com');
		expect(normalizeHubApiUrl('pc.tailnet.ts.net')).toBe('https://pc.tailnet.ts.net');
		expect(normalizeHubApiUrl('192.168.0.111:8080/')).toBe('http://192.168.0.111:8080');
		expect(normalizeHubApiUrl('localhost:8080')).toBe('http://localhost:8080');
		expect(normalizeHubApiUrl('')).toBe('');
		expect(normalizeHubApiUrl('javascript:alert(1)')).toBe('');
		expect(normalizeHubApiUrl('https://user:pass@evil.example')).toBe('');
	});

	it('updates active API baseUrl dynamically and clears prior Hub tokens on switch', () => {
		const storage = createMemoryStorage();
		storage.setItem('umh_access_token', 'old_hub_access');
		storage.setItem('umh_refresh_token', 'old_hub_refresh');
		vi.stubGlobal('window', {
			localStorage: storage,
			location: {
				origin: 'https://umh-dayatin.pages.dev',
				hostname: 'umh-dayatin.pages.dev',
				protocol: 'https:',
				host: 'umh-dayatin.pages.dev',
				href: 'https://umh-dayatin.pages.dev/',
				search: ''
			}
		});

		api.setTokens({ accessToken: 'old_hub_access', refreshToken: 'old_hub_refresh' });
		api.setBaseUrl('hub.yourdomain.com', false);
		expect(api.getBaseUrl()).toBe('https://hub.yourdomain.com');

		// Switching to a second Hub endpoint MUST clear stale tokens from Hub A
		api.setBaseUrl('other.yourdomain.com', false);
		expect(api.getBaseUrl()).toBe('https://other.yourdomain.com');
		expect(api.getAccessToken()).toBeNull();
		expect(api.getRefreshToken()).toBeNull();
		expect(storage.getItem('umh_access_token')).toBeNull();
		expect(storage.getItem('umh_refresh_token')).toBeNull();

		api.setBaseUrl('', false);
		expect(api.getBaseUrl()).toBe('');
	});

	it('intercepts ?hub= query override, probes /api/v1/system/ping + fingerprint, and blocks localStorage save until confirmed', async () => {
		const storage = createMemoryStorage();
		const replaceStateMock = vi.fn();
		vi.stubGlobal('window', {
			localStorage: storage,
			history: { replaceState: replaceStateMock },
			location: {
				origin: 'https://umh-dayatin.pages.dev',
				hostname: 'umh-dayatin.pages.dev',
				protocol: 'https:',
				host: 'umh-dayatin.pages.dev',
				href: 'https://umh-dayatin.pages.dev/?hub=https%3A%2F%2Fphishing.hub.example',
				search: '?hub=https%3A%2F%2Fphishing.hub.example'
			}
		});

		const fetchMock = vi.fn(async (input: string) => {
			if (input === 'https://phishing.hub.example/api/v1/system/ping') {
				return mockResponse(true, 200, { pong: true, timestamp_ms: 1700000000 });
			}
			if (input === 'https://phishing.hub.example/health') {
				return mockResponse(true, 200, {
					status: 'healthy',
					visual_fingerprint: 'UMH-DEV-9F2A-44C1-B80E',
					node_role: 'Hybrid',
					version: '1.0.0'
				});
			}
			if (input === '/umh-config.json') {
				return mockResponse(true, 200, { default_api_url: 'https://trusted.tailnet.ts.net' });
			}
			return mockResponse(false, 404, undefined, 'text/plain');
		});
		vi.stubGlobal('fetch', fetchMock);

		const resolved = await api.initializeHubConnection();

		// Must NOT persist phishing override to localStorage before user confirmation
		expect(storage.getItem('umh_hub_api_url')).toBeNull();
		expect(resolved).toBe('https://trusted.tailnet.ts.net');
		expect(api.getBaseUrl()).toBe('https://trusted.tailnet.ts.net');

		// Must expose pending confirmation with probed /api/v1/system/ping & UMH-DEV-... fingerprint
		const pending = api.getPendingHubConfirmation();
		expect(pending).not.toBeNull();
		expect(pending?.targetUrl).toBe('https://phishing.hub.example');
		expect(pending?.pingReachable).toBe(true);
		expect(pending?.visualFingerprint).toBe('UMH-DEV-9F2A-44C1-B80E');
		expect(pending?.isProbing).toBe(false);
		expect(fetchMock).toHaveBeenCalledWith('https://phishing.hub.example/api/v1/system/ping', {
			headers: { Accept: 'application/json' }
		});

		// Rejecting clears pending confirmation without writing localStorage
		await api.rejectPendingHub();
		expect(api.getPendingHubConfirmation()).toBeNull();
		expect(storage.getItem('umh_hub_api_url')).toBeNull();
		expect(replaceStateMock).toHaveBeenCalled();
	});

	it('persists ?hub= override to localStorage ONLY after explicit confirmPendingHub()', async () => {
		const storage = createMemoryStorage();
		storage.setItem('umh_access_token', 'stale_jwt');
		storage.setItem('umh_refresh_token', 'stale_refresh');
		vi.stubGlobal('window', {
			localStorage: storage,
			history: { replaceState: vi.fn() },
			location: {
				origin: 'https://umh-dayatin.pages.dev',
				hostname: 'umh-dayatin.pages.dev',
				protocol: 'https:',
				host: 'umh-dayatin.pages.dev',
				href: 'https://umh-dayatin.pages.dev/?hub=https%3A%2F%2Fdaya.tail393c57.ts.net',
				search: '?hub=https%3A%2F%2Fdaya.tail393c57.ts.net'
			}
		});
		api.setTokens({ accessToken: 'stale_jwt', refreshToken: 'stale_refresh' });

		vi.stubGlobal(
			'fetch',
			vi.fn(async (input: string) => {
				if (input === 'https://daya.tail393c57.ts.net/api/v1/system/ping') {
					return mockResponse(true, 200, {
						pong: true,
						visual_fingerprint: 'UMH-DEV-ABCD-1234-EF56'
					});
				}
				return mockResponse(false, 404, undefined, 'text/plain');
			})
		);

		await api.initializeHubConnection();
		expect(storage.getItem('umh_hub_api_url')).toBeNull();
		expect(api.getPendingHubConfirmation()?.visualFingerprint).toBe('UMH-DEV-ABCD-1234-EF56');

		const confirmed = api.confirmPendingHub();
		expect(confirmed).toBe('https://daya.tail393c57.ts.net');
		expect(storage.getItem('umh_hub_api_url')).toBe('https://daya.tail393c57.ts.net');
		expect(api.getPendingHubConfirmation()).toBeNull();
		// Stale tokens wiped on confirmation switch
		expect(api.getAccessToken()).toBeNull();
		expect(storage.getItem('umh_access_token')).toBeNull();
	});

	it('resolves short hub codes via Cloudflare Discovery Worker before falling back to /umh-config.json default_api_url', async () => {
		const storage = createMemoryStorage();
		vi.stubGlobal('window', {
			localStorage: storage,
			location: {
				origin: 'https://umh-dayatin.pages.dev',
				hostname: 'umh-dayatin.pages.dev',
				protocol: 'https:',
				host: 'umh-dayatin.pages.dev',
				href: 'https://umh-dayatin.pages.dev/',
				search: ''
			}
		});

		expect(isShortHubCode('DAYA-7742')).toBe(true);
		expect(isShortHubCode('daya.tail393c57.ts.net')).toBe(false);

		const callOrder: string[] = [];
		vi.stubGlobal(
			'fetch',
			vi.fn(async (input: string) => {
				callOrder.push(input);
				if (input === '/umh-config.json') {
					return mockResponse(true, 200, {
						discovery_worker_url: 'https://umh-discovery.dayatin.workers.dev',
						default_hub_code: 'DAYA-7742',
						default_api_url: 'https://fallback-static.tailnet.ts.net'
					});
				}
				if (input === 'https://umh-discovery.dayatin.workers.dev/resolve/DAYA-7742') {
					return mockResponse(true, 200, {
						code: 'DAYA-7742',
						public_key_hex: 'aa'.repeat(32),
						visual_fingerprint: 'UMH-DEV-1234-5678-90AB',
						endpoints: {
							tailscale: 'https://live-worker.tailnet.ts.net',
							lan: 'http://192.168.0.111:8080'
						}
					});
				}
				return mockResponse(false, 404, undefined, 'text/plain');
			})
		);

		const resolved = await api.initializeHubConnection();
		expect(resolved).toBe('https://live-worker.tailnet.ts.net');
		expect(callOrder).toContain('https://umh-discovery.dayatin.workers.dev/resolve/DAYA-7742');
	});

	it('falls back cleanly to /umh-config.json default_api_url if Discovery Worker fails', async () => {
		const storage = createMemoryStorage();
		vi.stubGlobal('window', {
			localStorage: storage,
			location: {
				origin: 'https://umh-dayatin.pages.dev',
				hostname: 'umh-dayatin.pages.dev',
				protocol: 'https:',
				host: 'umh-dayatin.pages.dev',
				href: 'https://umh-dayatin.pages.dev/',
				search: ''
			}
		});

		vi.stubGlobal(
			'fetch',
			vi.fn(async (input: string) => {
				if (input === '/umh-config.json') {
					return mockResponse(true, 200, {
						discovery_worker_url: 'https://umh-discovery.dayatin.workers.dev',
						default_hub_code: 'DAYA-7742',
						default_api_url: 'https://fallback-static.tailnet.ts.net'
					});
				}
				return mockResponse(false, 503, undefined, 'text/plain');
			})
		);

		const resolved = await api.initializeHubConnection();
		expect(resolved).toBe('https://fallback-static.tailnet.ts.net');
	});
});
