/**
 * Core Typed HTTP API Client with Automatic Token Injection and Refresh Interception.
 * Conforms to FR-IAM-001, FR-IAM-005, NFR-SEC-001, NFR-SEC-003.
 */

import type { ApiErrorResponse, TokenPair } from '$lib/types/auth';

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

	constructor(baseUrl = '') {
		this.baseUrl = baseUrl.replace(/\/$/, '');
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
