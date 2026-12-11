/**
 * Core Typed HTTP API Client with Automatic Token Injection and Refresh Interception.
 * Conforms to FR-IAM-001, FR-IAM-005, NFR-SEC-001, NFR-SEC-003.
 */

import type { ApiErrorResponse, TokenPair } from '$lib/types/auth';
import { wsClient } from './ws';

const HUB_URL_STORAGE_KEY = 'umh_hub_api_url';

export function normalizeHubApiUrl(raw: string): string {
	const trimmed = raw.trim().replace(/\/+$/, '');
	if (!trimmed) return '';
	if (/^[a-zA-Z][a-zA-Z0-9+.-]*:\/\//.test(trimmed)) {
		return trimmed;
	}
	const hostOnly = trimmed.split('/')[0].split(':')[0].toLowerCase();
	const isLocal =
		hostOnly === 'localhost' ||
		hostOnly.startsWith('127.') ||
		hostOnly.startsWith('192.168.') ||
		hostOnly.startsWith('10.') ||
		hostOnly.endsWith('.local');
	return `${isLocal ? 'http' : 'https'}://${trimmed}`;
}

export class ApiClientError extends Error {
	code: string;
	status: number;
	details?: unknown;

	constructor(message: string, code = 'API_ERROR', status = 500, details?: unknown) {
		super(message);
		this.name = 'ApiClientError';
		this.code = code;
		this.status = status;
		this.details = details;
	}
}

type TokenRefreshListener = (tokens: TokenPair | null) => void;

class ApiClient {
	private baseUrl: string;
	private accessToken: string | null = null;
	private refreshToken: string | null = null;
	private isRefreshing = false;
	private refreshQueue: Array<(token: string | null) => void> = [];
	private tokenListeners: TokenRefreshListener[] = [];
	private discoveryPromise: Promise<string> | null = null;

	constructor(baseUrl = '') {
		this.baseUrl = baseUrl.replace(/\/$/, '');
	}

	/**
	 * Sets the target Hub API base URL at runtime (e.g. from Cloudflare Pages UI to a remote/Tailscale Hub)
	 * and updates WebSocket transport simultaneously.
	 */
	public setBaseUrl(rawUrl: string, persist = true) {
		const normalized = normalizeHubApiUrl(rawUrl);
		this.baseUrl = normalized;
		if (persist && typeof window !== 'undefined') {
			if (normalized) {
				window.localStorage.setItem(HUB_URL_STORAGE_KEY, normalized);
			} else {
				window.localStorage.removeItem(HUB_URL_STORAGE_KEY);
			}
		}
		wsClient.setApiBaseUrl(normalized);
	}

	/**
	 * Clears any local override and re-runs discovery from `/umh-config.json` / same-origin.
	 */
	public async resetToDefaultOrigin(): Promise<string> {
		if (typeof window !== 'undefined') {
			window.localStorage.removeItem(HUB_URL_STORAGE_KEY);
		}
		this.baseUrl = '';
		this.discoveryPromise = null;
		wsClient.setApiBaseUrl('');
		return this.initializeHubConnection();
	}

	/**
	 * Auto-discovers the active Hub API endpoint when loaded from a static host (Cloudflare Pages)
	 * vs directly from `umh-host`, honoring `?hub=...` query overrides and saved `localStorage`.
	 */
	public async initializeHubConnection(): Promise<string> {
		if (typeof window === 'undefined') return this.baseUrl;
		if (this.discoveryPromise) return this.discoveryPromise;

		this.discoveryPromise = (async () => {
			// 1. Explicit URL query override (?hub=https://...)
			try {
				const params = new URLSearchParams(window.location.search);
				const queryHub = params.get('hub');
				if (queryHub && queryHub.trim()) {
					this.setBaseUrl(queryHub, true);
					return this.baseUrl;
				}
			} catch {
				// Ignore malformed URL query
			}

			// 2. Saved browser override in localStorage
			const saved = window.localStorage.getItem(HUB_URL_STORAGE_KEY);
			if (saved && saved.trim()) {
				this.setBaseUrl(saved, false);
				return this.baseUrl;
			}

			// 3. Check if current origin serves UMH API directly (same-origin umh-host mode)
			try {
				const res = await fetch('/api/v1/system/ping', {
					headers: { Accept: 'application/json' }
				});
				const ct = res.headers.get('content-type') || '';
				if (res.ok && ct.includes('application/json')) {
					this.setBaseUrl('', false);
					return '';
				}
			} catch {
				// Same-origin API unreachable; check static Cloudflare discovery manifest
			}

			// 4. Static Cloudflare Pages discovery manifest (`/umh-config.json`)
			try {
				const cfgRes = await fetch('/umh-config.json', {
					headers: { Accept: 'application/json' }
				});
				if (cfgRes.ok) {
					const cfg = (await cfgRes.json()) as { default_api_url?: string };
					if (cfg.default_api_url && cfg.default_api_url.trim()) {
						this.setBaseUrl(cfg.default_api_url, false);
						return this.baseUrl;
					}
				}
			} catch {
				// Fallback to relative origin
			}

			return this.baseUrl;
		})();

		return this.discoveryPromise;
	}

	public setTokens(tokens: { accessToken: string | null; refreshToken: string | null }) {
		this.accessToken = tokens.accessToken;
		this.refreshToken = tokens.refreshToken;
	}

	public getBaseUrl(): string {
		return this.baseUrl;
	}

	public getAccessToken(): string | null {
		return this.accessToken;
	}

	public getRefreshToken(): string | null {
		return this.refreshToken;
	}

	public onTokenChange(listener: TokenRefreshListener) {
		this.tokenListeners.push(listener);
		return () => {
			this.tokenListeners = this.tokenListeners.filter((l) => l !== listener);
		};
	}

	private notifyTokenListeners(tokens: TokenPair | null) {
		for (const listener of this.tokenListeners) {
			listener(tokens);
		}
	}

	public async request<T>(endpoint: string, options: RequestInit = {}): Promise<T> {
		const url = `${this.baseUrl}${endpoint.startsWith('/') ? endpoint : `/${endpoint}`}`;
		const headers = new Headers(options.headers || {});

		const isBinaryBody =
			options.body instanceof ArrayBuffer ||
			options.body instanceof Uint8Array ||
			(typeof Blob !== 'undefined' && options.body instanceof Blob);

		if (!headers.has('Content-Type') && !(options.body instanceof FormData) && !isBinaryBody) {
			headers.set('Content-Type', 'application/json');
		}

		if (this.accessToken && !headers.has('Authorization')) {
			headers.set('Authorization', `Bearer ${this.accessToken}`);
		}

		let response = await fetch(url, { ...options, headers });

		// Handle 401 Unauthorized with token refresh retry
		if (response.status === 401 && this.refreshToken && !endpoint.includes('/auth/refresh') && !endpoint.includes('/auth/login')) {
			const newAccessToken = await this.performTokenRefresh();
			if (newAccessToken) {
				headers.set('Authorization', `Bearer ${newAccessToken}`);
				response = await fetch(url, { ...options, headers });
			}
		}

		if (!response.ok) {
			let errorBody: ApiErrorResponse | null = null;
			try {
				errorBody = await response.json();
			} catch {
				// Non-JSON error response
			}

			const code = errorBody?.error?.code || `HTTP_${response.status}`;
			const message = errorBody?.error?.message || response.statusText || 'Unknown server error';
			const details = errorBody?.error?.details;

			throw new ApiClientError(message, code, response.status, details);
		}

		if (response.status === 204) {
			return undefined as unknown as T;
		}

		return (await response.json()) as T;
	}

	private async performTokenRefresh(): Promise<string | null> {
		if (this.isRefreshing) {
			return new Promise((resolve) => {
				this.refreshQueue.push(resolve);
			});
		}

		this.isRefreshing = true;

		try {
			if (!this.refreshToken) {
				this.drainRefreshQueue(null);
				return null;
			}

			const res = await fetch(`${this.baseUrl}/api/v1/auth/refresh`, {
				method: 'POST',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify({ refresh_token: this.refreshToken })
			});

			if (!res.ok) {
				// Refresh failed - tokens invalid or revoked
				this.setTokens({ accessToken: null, refreshToken: null });
				this.notifyTokenListeners(null);
				this.drainRefreshQueue(null);
				return null;
			}

			const tokenPair: TokenPair = await res.json();
			this.setTokens({
				accessToken: tokenPair.access_token,
				refreshToken: tokenPair.refresh_token
			});
			this.notifyTokenListeners(tokenPair);
			this.drainRefreshQueue(tokenPair.access_token);
			return tokenPair.access_token;
		} catch {
			this.setTokens({ accessToken: null, refreshToken: null });
			this.notifyTokenListeners(null);
			this.drainRefreshQueue(null);
			return null;
		} finally {
			this.isRefreshing = false;
		}
	}

	private drainRefreshQueue(token: string | null) {
		for (const resolve of this.refreshQueue) {
			resolve(token);
		}
		this.refreshQueue = [];
	}

	// Convenience HTTP verbs
	public get<T>(endpoint: string, headers?: HeadersInit): Promise<T> {
		return this.request<T>(endpoint, { method: 'GET', headers });
	}

	public post<T>(endpoint: string, body?: unknown, headers?: HeadersInit): Promise<T> {
		return this.request<T>(endpoint, {
			method: 'POST',
			headers,
			body: body ? JSON.stringify(body) : undefined
		});
	}

	public put<T>(endpoint: string, body?: unknown, headers?: HeadersInit): Promise<T> {
		return this.request<T>(endpoint, {
			method: 'PUT',
			headers,
			body: body ? JSON.stringify(body) : undefined
		});
	}

	public putRaw<T>(endpoint: string, body: BodyInit, headers?: HeadersInit): Promise<T> {
		const reqHeaders = new Headers(headers || {});
		if (!reqHeaders.has('Content-Type')) {
			reqHeaders.set('Content-Type', 'application/octet-stream');
		}
		return this.request<T>(endpoint, {
			method: 'PUT',
			headers: reqHeaders,
			body
		});
	}

	public delete<T>(endpoint: string, headers?: HeadersInit): Promise<T> {
		return this.request<T>(endpoint, { method: 'DELETE', headers });
	}
}

export const api = new ApiClient();
