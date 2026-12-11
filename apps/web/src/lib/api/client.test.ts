import { describe, expect, it } from 'vitest';
import { normalizeHubApiUrl, api } from './client';

describe('Split-Origin Cloudflare & Hub API Client', () => {
	it('normalizes bare domains to HTTPS and local/LAN endpoints to HTTP', () => {
		expect(normalizeHubApiUrl('api.yourdomain.com/')).toBe('https://api.yourdomain.com');
		expect(normalizeHubApiUrl('pc.tailnet.ts.net')).toBe('https://pc.tailnet.ts.net');
		expect(normalizeHubApiUrl('192.168.0.111:8080/')).toBe('http://192.168.0.111:8080');
		expect(normalizeHubApiUrl('localhost:8080')).toBe('http://localhost:8080');
		expect(normalizeHubApiUrl('')).toBe('');
	});

	it('updates active API baseUrl dynamically at runtime', () => {
		api.setBaseUrl('hub.yourdomain.com', false);
		expect(api.getBaseUrl()).toBe('https://hub.yourdomain.com');

		api.setBaseUrl('', false);
		expect(api.getBaseUrl()).toBe('');
	});
});
