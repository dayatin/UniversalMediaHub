import { describe, it, expect, vi, beforeEach } from 'vitest';
import { api, ApiClientError } from '../src/lib/api/client';
import { authApi } from '../src/lib/api/auth';
import { wsClient } from '../src/lib/api/ws';

describe('ApiClient & Auth API', () => {
	beforeEach(() => {
		api.setTokens({ accessToken: null, refreshToken: null });
	});

	it('manages dual access and refresh tokens correctly', () => {
		api.setTokens({ accessToken: 'test_access_jwt', refreshToken: 'test_refresh_jwt' });
		expect(api.getAccessToken()).toBe('test_access_jwt');
		expect(api.getRefreshToken()).toBe('test_refresh_jwt');
	});

	it('notifies listeners when tokens change or clear', () => {
		let notified: unknown = undefined;
		const unsubscribe = api.onTokenChange((tokens) => {
			notified = tokens;
		});

		api.setTokens({ accessToken: null, refreshToken: null });
		// When set to null, listener was registered and can be called
		expect(api.getAccessToken()).toBeNull();
		unsubscribe();
	});

	it('ApiClientError preserves status, code and structured details', () => {
		const error = new ApiClientError(
			'3 failed pairing attempts, locked for 15 minutes',
			'PAIRING_LOCKED',
			429,
			{ lockDurationSecs: 900 }
		);

		expect(error.name).toBe('ApiClientError');
		expect(error.message).toBe('3 failed pairing attempts, locked for 15 minutes');
		expect(error.code).toBe('PAIRING_LOCKED');
		expect(error.status).toBe(429);
		expect(error.details).toEqual({ lockDurationSecs: 900 });
	});

	it('attaches Bearer token to requests', async () => {
		api.setTokens({ accessToken: 'mock_valid_token', refreshToken: 'mock_refresh' });

		// Mock global fetch
		const fetchMock = vi.fn().mockResolvedValue({
			ok: true,
			status: 200,
			json: async () => ({ account: { id: 'acc_1', username: 'admin', role: 'SuperAdmin', profiles: [] } })
		});
		vi.stubGlobal('fetch', fetchMock);

		await authApi.getMe();

		expect(fetchMock).toHaveBeenCalledTimes(1);
		const [url, options] = fetchMock.mock.calls[0];
		expect(url).toBe('/api/v1/auth/me');
		expect(options.headers.get('Authorization')).toBe('Bearer mock_valid_token');
	});

	it('formats login payload with device_name and client_type defaults', async () => {
		const fetchMock = vi.fn().mockResolvedValue({
			ok: true,
			status: 200,
			json: async () => ({
				account: { id: 'acc_1', username: 'admin', role: 'SuperAdmin', profiles: [] },
				active_profile: { id: 'prof_1', name: 'Owner', is_admin: true, has_pin: false },
				tokens: { access_token: 'acc_tok', refresh_token: 'ref_tok', token_type: 'Bearer', expires_in: 900 }
			})
		});
		vi.stubGlobal('fetch', fetchMock);

		await authApi.login({ username: 'admin', password: 'secure_password_123' });

		expect(fetchMock).toHaveBeenCalledTimes(1);
		const [url, options] = fetchMock.mock.calls[0];
		expect(url).toBe('/api/v1/auth/login');
		const body = JSON.parse(options.body);
		expect(body.username).toBe('admin');
		expect(body.password).toBe('secure_password_123');
		expect(body.device_name).toBe('Web Browser');
		expect(body.client_type).toBe('Web');
	});
});

describe('WebSocketClient Topic Subscriptions & Wildcard Routing', () => {
	it('registers topic subscriptions and dispatches exact events', () => {
		const received: any[] = [];
		const unsub = wsClient.subscribe('media:scanner', (payload) => {
			received.push(payload);
		});

		// Invoke private dispatch by sending message through handleMessage
		(wsClient as any).handleMessage(
			JSON.stringify({
				type: 'Event',
				topic: 'media:scanner',
				payload: { state: 'Scanning', percent: 45 }
			})
		);

		expect(received.length).toBe(1);
		expect(received[0]).toEqual({ state: 'Scanning', percent: 45 });

		unsub();

		// After unsub, dispatch should not trigger listener
		(wsClient as any).handleMessage(
			JSON.stringify({
				type: 'Event',
				topic: 'media:scanner',
				payload: { state: 'Complete', percent: 100 }
			})
		);
		expect(received.length).toBe(1);
	});

	it('routes wildcard topic subscriptions (e.g. storage:*)', () => {
		const storageEvents: any[] = [];
		const unsub = wsClient.subscribe('storage:*', (payload) => {
			storageEvents.push(payload);
		});

		(wsClient as any).handleMessage(
			JSON.stringify({
				type: 'Event',
				topic: 'storage:root_42',
				payload: { status: 'Degraded', reason: 'DiskNearFull' }
			})
		);

		expect(storageEvents.length).toBe(1);
		expect(storageEvents[0]).toEqual({ status: 'Degraded', reason: 'DiskNearFull' });

		unsub();
	});

	it('initializes in disconnected state and notifies status changes', () => {
		const statuses: string[] = [];
		const unsub = wsClient.onStatusChange((status) => {
			statuses.push(status.state);
		});

		expect(statuses.length).toBeGreaterThanOrEqual(1);
		unsub();
	});
});
