/**
 * Core Typed HTTP API Client with Automatic Token Injection and Refresh Interception.
 * Conforms to FR-IAM-001, FR-IAM-005, NFR-SEC-001, NFR-SEC-003.
 */

import type { ApiErrorResponse, TokenPair } from '$lib/types/auth';
import { wsClient } from './ws';

const HUB_URL_STORAGE_KEY = 'umh_hub_api_url';
const HUB_CODE_STORAGE_KEY = 'umh_hub_code';
const DISCOVERY_WORKER_STORAGE_KEY = 'umh_discovery_worker_url';
const ACCESS_TOKEN_STORAGE_KEY = 'umh_access_token';
const REFRESH_TOKEN_STORAGE_KEY = 'umh_refresh_token';

export interface StaticDiscoveryConfig {
	default_api_url?: string;
	default_hub_code?: string;
	discovery_worker_url?: string;
	cloudflare_web_url?: string;
}

export interface WorkerDiscoveryRecord {
	code: string;
	public_key_hex: string;
	visual_fingerprint: string | null;
	endpoints: {
		tailscale?: string;
		lan?: string;
		relay?: string;
		public_url?: string;
	};
	resolvedUrl: string;
}

export function isShortHubCode(raw: string): boolean {
	const trimmed = raw.trim();
	if (!trimmed || trimmed.includes('.') || trimmed.includes(':') || trimmed.includes('/')) {
		return false;
	}
	if (trimmed.toLowerCase() === 'localhost') {
		return false;
	}
	return /^[A-Za-z0-9-]{4,32}$/.test(trimmed);
}

export interface PendingHubOverride {
	targetUrl: string;
	pingReachable: boolean;
	visualFingerprint: string | null;
	nodeRole: string | null;
	version: string | null;
	probeError: string | null;
	isProbing: boolean;
}

export interface HubProbeResult {
	targetUrl: string;
	pingReachable: boolean;
	visualFingerprint: string | null;
	nodeRole: string | null;
	version: string | null;
	probeError: string | null;
}

type PendingHubListener = (pending: PendingHubOverride | null) => void;

export function normalizeHubApiUrl(raw: string): string {
	const trimmed = raw.trim().replace(/\/+$/, '');
	if (!trimmed || /\s/.test(trimmed)) return '';

	let withScheme = trimmed;
	if (/^[a-zA-Z][a-zA-Z0-9+.-]*:\/\//.test(trimmed)) {
		if (!/^https?:\/\//i.test(trimmed)) {
			return '';
		}
	} else {
		const colonIdx = trimmed.indexOf(':');
		if (colonIdx !== -1) {
			const afterColon = trimmed.slice(colonIdx + 1).split('/')[0];
			if (!/^\d+$/.test(afterColon)) {
				return '';
			}
		}
		const hostOnly = trimmed.split('/')[0].split(':')[0].toLowerCase();
		const isLocal =
			hostOnly === 'localhost' ||
			hostOnly.startsWith('127.') ||
			hostOnly.startsWith('192.168.') ||
			hostOnly.startsWith('10.') ||
			hostOnly.endsWith('.local');
		withScheme = `${isLocal ? 'http' : 'https'}://${trimmed}`;
	}

	try {
		const parsed = new URL(withScheme);
		if (parsed.protocol !== 'http:' && parsed.protocol !== 'https:') {
			return '';
		}
		if (parsed.username || parsed.password || !parsed.hostname) {
			return '';
		}
		return parsed.origin;
	} catch {
		return '';
	}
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
	private pendingHubListeners: PendingHubListener[] = [];
	private pendingHubConfirmation: PendingHubOverride | null = null;
	private discoveryPromise: Promise<string> | null = null;

	constructor(baseUrl = '') {
		this.baseUrl = normalizeHubApiUrl(baseUrl);
	}

	private clearSessionTokensOnHubSwitch() {
		const hadTokens = Boolean(this.accessToken || this.refreshToken);
		this.accessToken = null;
		this.refreshToken = null;
		if (typeof window !== 'undefined' && window.localStorage) {
			window.localStorage.removeItem?.(ACCESS_TOKEN_STORAGE_KEY);
			window.localStorage.removeItem?.(REFRESH_TOKEN_STORAGE_KEY);
		}
		wsClient.setToken(null);
		if (hadTokens) {
			this.notifyTokenListeners(null);
		}
	}

	private notifyPendingHubListeners() {
		const snapshot = this.pendingHubConfirmation ? { ...this.pendingHubConfirmation } : null;
		for (const listener of this.pendingHubListeners) {
			listener(snapshot);
		}
	}

	public getPendingHubConfirmation(): PendingHubOverride | null {
		return this.pendingHubConfirmation ? { ...this.pendingHubConfirmation } : null;
	}

	public onPendingHubChange(listener: PendingHubListener): () => void {
		this.pendingHubListeners.push(listener);
		listener(this.getPendingHubConfirmation());
		return () => {
			this.pendingHubListeners = this.pendingHubListeners.filter((l) => l !== listener);
		};
	}

	private stripHubQueryParam() {
		if (typeof window === 'undefined' || !window.location) return;
		try {
			const url = new URL(window.location.href);
			if (url.searchParams.has('hub') || url.searchParams.has('code')) {
				url.searchParams.delete('hub');
				url.searchParams.delete('code');
				window.history?.replaceState?.(null, '', url.toString());
			}
		} catch {
			// Ignore read-only test window.location stubs
		}
	}

	private async fetchStaticDiscoveryConfig(): Promise<StaticDiscoveryConfig | null> {
		try {
			const cfgRes = await fetch('/umh-config.json', {
				headers: { Accept: 'application/json' }
			});
			if (!cfgRes.ok) return null;
			return (await cfgRes.json()) as StaticDiscoveryConfig;
		} catch {
			return null;
		}
	}

	/**
	 * Resolves a short Hub code (`XXXX-XXXX`) against the zero-knowledge Cloudflare Discovery Worker (`GET /resolve/:code`).
	 */
	public async resolveHubCodeViaWorker(
		rawCode: string,
		explicitWorkerUrl?: string
	): Promise<WorkerDiscoveryRecord | null> {
		if (!isShortHubCode(rawCode)) return null;
		const normalizedCode = rawCode.trim().toUpperCase();

		let workerCandidate = explicitWorkerUrl?.trim() || '';
		if (!workerCandidate && typeof window !== 'undefined') {
			try {
				const params = new URLSearchParams(window.location?.search || '');
				workerCandidate =
					params.get('discovery')?.trim() ||
					window.localStorage?.getItem?.(DISCOVERY_WORKER_STORAGE_KEY)?.trim() ||
					'';
			} catch {
				// Ignore malformed search params
			}
		}
		if (!workerCandidate) {
			const staticCfg = await this.fetchStaticDiscoveryConfig();
			workerCandidate = staticCfg?.discovery_worker_url?.trim() || '';
		}
		const cleanWorker = normalizeHubApiUrl(workerCandidate);
		if (!cleanWorker) return null;

		try {
			const res = await fetch(`${cleanWorker}/resolve/${encodeURIComponent(normalizedCode)}`, {
				headers: { Accept: 'application/json' }
			});
			if (!res.ok) return null;
			const data = (await res.json()) as {
				code?: string;
				public_key_hex?: string;
				visual_fingerprint?: string | null;
				endpoints?: {
					tailscale?: string;
					lan?: string;
					relay?: string;
					public_url?: string;
				};
			};
			const ep = data.endpoints || {};
			const preferred =
				normalizeHubApiUrl(ep.tailscale || '') ||
				normalizeHubApiUrl(ep.public_url || '') ||
				normalizeHubApiUrl(ep.lan || '');
			if (!preferred) return null;
			return {
				code: (data.code || normalizedCode).toUpperCase(),
				public_key_hex: data.public_key_hex || '',
				visual_fingerprint: data.visual_fingerprint ?? null,
				endpoints: ep,
				resolvedUrl: preferred
			};
		} catch {
			return null;
		}
	}

	/**
	 * Probes a candidate Hub URL via `/api/v1/system/ping` (and `/health` when fingerprint
	 * is not embedded in ping) to retrieve the host's cryptographic `UMH-DEV-...` identity.
	 */
	public async probeHubEndpoint(rawUrl: string): Promise<HubProbeResult> {
		const targetUrl = normalizeHubApiUrl(rawUrl);
		if (!targetUrl) {
			return {
				targetUrl: '',
				pingReachable: false,
				visualFingerprint: null,
				nodeRole: null,
				version: null,
				probeError: 'Invalid Hub URL. Only http:// and https:// endpoints are permitted.'
			};
		}

		let pingReachable = false;
		let visualFingerprint: string | null = null;
		let nodeRole: string | null = null;
		let version: string | null = null;
		let probeError: string | null = null;

		try {
			const pingRes = await fetch(`${targetUrl}/api/v1/system/ping`, {
				headers: { Accept: 'application/json' }
			});
			const pingCt = pingRes.headers?.get?.('content-type') || '';
			if (pingRes.ok && (!pingCt || pingCt.includes('application/json'))) {
				const pingJson = (await pingRes.json()) as {
					pong?: boolean;
					visual_fingerprint?: string;
					node_role?: string;
					version?: string;
				};
				pingReachable = pingJson.pong !== false;
				if (typeof pingJson.visual_fingerprint === 'string' && pingJson.visual_fingerprint.trim()) {
					visualFingerprint = pingJson.visual_fingerprint.trim();
				}
				if (typeof pingJson.node_role === 'string' && pingJson.node_role.trim()) {
					nodeRole = pingJson.node_role.trim();
				}
				if (typeof pingJson.version === 'string' && pingJson.version.trim()) {
					version = pingJson.version.trim();
				}
			} else {
				probeError = `Ping returned HTTP ${pingRes.status}`;
			}
		} catch (err: any) {
			probeError = err?.message || 'Unable to reach /api/v1/system/ping on target Hub';
		}

		if (pingReachable && !visualFingerprint) {
			try {
				const healthRes = await fetch(`${targetUrl}/health`, {
					headers: { Accept: 'application/json' }
				});
				if (healthRes.ok) {
					const healthJson = (await healthRes.json()) as {
						visual_fingerprint?: string;
						node_role?: string;
						version?: string;
					};
					if (typeof healthJson.visual_fingerprint === 'string' && healthJson.visual_fingerprint.trim()) {
						visualFingerprint = healthJson.visual_fingerprint.trim();
					}
					if (!nodeRole && typeof healthJson.node_role === 'string' && healthJson.node_role.trim()) {
						nodeRole = healthJson.node_role.trim();
					}
					if (!version && typeof healthJson.version === 'string' && healthJson.version.trim()) {
						version = healthJson.version.trim();
					}
				}
			} catch {
				// Optional fingerprint enrichment if /health is unreachable
			}
		}

		return {
			targetUrl,
			pingReachable,
			visualFingerprint,
			nodeRole,
			version,
			probeError
		};
	}

	/**
	 * Confirms the pending `?hub=` override, persists it to `localStorage`,
	 * and rotates/clears any session tokens from the previous Hub endpoint.
	 */
	public confirmPendingHub(): string {
		const pending = this.pendingHubConfirmation;
		if (!pending) return this.baseUrl;
		this.pendingHubConfirmation = null;
		this.setBaseUrl(pending.targetUrl, true);
		this.stripHubQueryParam();
		this.notifyPendingHubListeners();
		return this.baseUrl;
	}

	/**
	 * Rejects the pending `?hub=` override without modifying `localStorage` or `baseUrl`.
	 */
	public async rejectPendingHub(): Promise<string> {
		this.pendingHubConfirmation = null;
		this.stripHubQueryParam();
		this.notifyPendingHubListeners();
		this.discoveryPromise = null;
		return this.initializeHubConnection(true);
	}

	/**
	 * Sets the target Hub API base URL at runtime (e.g. from Cloudflare Pages UI to a remote/Tailscale Hub),
	 * hardening token state when switching Hub origins and updating WebSocket transport simultaneously.
	 */
	public setBaseUrl(rawUrl: string, persist = true) {
		const previous = this.baseUrl;
		const normalized = normalizeHubApiUrl(rawUrl);
		if (previous && normalized !== previous) {
			this.clearSessionTokensOnHubSwitch();
		} else if (!previous && normalized && persist) {
			const currentOrigin =
				typeof window !== 'undefined' && window.location?.origin
					? normalizeHubApiUrl(window.location.origin)
					: '';
			if (!currentOrigin || normalized !== currentOrigin) {
				this.clearSessionTokensOnHubSwitch();
			}
		}
		this.baseUrl = normalized;
		if (persist && typeof window !== 'undefined' && window.localStorage) {
			if (normalized) {
				window.localStorage.setItem(HUB_URL_STORAGE_KEY, normalized);
			} else {
				window.localStorage.removeItem?.(HUB_URL_STORAGE_KEY);
			}
		}
		wsClient.setApiBaseUrl(normalized);
	}

	/**
	 * Clears any local override and re-runs discovery from `/umh-config.json` / same-origin.
	 */
	public async resetToDefaultOrigin(): Promise<string> {
		if (typeof window !== 'undefined' && window.localStorage) {
			window.localStorage.removeItem?.(HUB_URL_STORAGE_KEY);
		}
		this.pendingHubConfirmation = null;
		this.notifyPendingHubListeners();
		this.clearSessionTokensOnHubSwitch();
		this.baseUrl = '';
		this.discoveryPromise = null;
		wsClient.setApiBaseUrl('');
		return this.initializeHubConnection();
	}

	/**
	 * Auto-discovers the active Hub API endpoint when loaded from a static host (Cloudflare Pages)
	 * vs directly from `umh-host`:
	 * 1. Intercepts `?hub=` / `?code=` overrides (resolving short hub codes via Discovery Worker first)
	 *    and probes `/api/v1/system/ping` + `UMH-DEV-...` fingerprint for explicit confirmation.
	 * 2. Restores saved `localStorage` override.
	 * 3. Checks same-origin `/api/v1/system/ping` (embedded `umh-host` mode).
	 * 4. Resolves configured/saved short hub code via Cloudflare Discovery Worker (`GET /resolve/:code`)
	 *    before falling back to `/umh-config.json`'s `default_api_url`.
	 */
	public async initializeHubConnection(ignoreQueryOverride = false): Promise<string> {
		if (typeof window === 'undefined') return this.baseUrl;
		if (this.discoveryPromise) return this.discoveryPromise;

		this.discoveryPromise = (async () => {
			const savedRaw = window.localStorage?.getItem?.(HUB_URL_STORAGE_KEY) || '';
			const saved = normalizeHubApiUrl(savedRaw);
			const currentOrigin = normalizeHubApiUrl(window.location?.origin || '');
			let cachedStaticCfg: StaticDiscoveryConfig | null | undefined;
			const getStaticCfg = async () => {
				if (cachedStaticCfg === undefined) {
					cachedStaticCfg = await this.fetchStaticDiscoveryConfig();
				}
				return cachedStaticCfg;
			};

			// 1. Intercept URL query override (?hub=https://... or ?hub=DAYA-7742 / ?code=DAYA-7742)
			if (!ignoreQueryOverride) {
				try {
					const params = new URLSearchParams(window.location?.search || '');
					const queryHub = params.get('hub') || params.get('code');
					const queryWorker = params.get('discovery') || undefined;
					if (queryHub && queryHub.trim()) {
						let candidate = '';
						let workerFingerprint: string | null = null;
						let resolutionError: string | null = null;

						if (isShortHubCode(queryHub)) {
							const workerRecord = await this.resolveHubCodeViaWorker(queryHub, queryWorker);
							if (workerRecord) {
								candidate = workerRecord.resolvedUrl;
								workerFingerprint = workerRecord.visual_fingerprint;
							} else {
								resolutionError = `Unable to resolve short hub code "${queryHub.trim().toUpperCase()}" via Discovery Worker.`;
							}
						} else {
							candidate = normalizeHubApiUrl(queryHub);
						}

						if (candidate && ((saved && candidate === saved) || (currentOrigin && candidate === currentOrigin))) {
							this.setBaseUrl(candidate === currentOrigin ? '' : candidate, false);
							return this.baseUrl;
						}
						if (candidate) {
							this.pendingHubConfirmation = {
								targetUrl: candidate,
								pingReachable: false,
								visualFingerprint: workerFingerprint,
								nodeRole: null,
								version: null,
								probeError: null,
								isProbing: true
							};
							this.notifyPendingHubListeners();
							const probe = await this.probeHubEndpoint(candidate);
							if (this.pendingHubConfirmation?.targetUrl === candidate) {
								this.pendingHubConfirmation = {
									targetUrl: candidate,
									pingReachable: probe.pingReachable,
									visualFingerprint: probe.visualFingerprint ?? workerFingerprint,
									nodeRole: probe.nodeRole,
									version: probe.version,
									probeError: probe.probeError,
									isProbing: false
								};
								this.notifyPendingHubListeners();
							}
						} else {
							this.pendingHubConfirmation = {
								targetUrl: queryHub.trim(),
								pingReachable: false,
								visualFingerprint: null,
								nodeRole: null,
								version: null,
								probeError:
									resolutionError ??
									'Rejected invalid ?hub= URL scheme (only http:// and https:// are allowed).',
								isProbing: false
							};
							this.notifyPendingHubListeners();
						}
					}
				} catch {
					// Ignore malformed URL query
				}
			}

			// 2. Saved browser override in localStorage
			if (saved) {
				this.setBaseUrl(saved, false);
				return this.baseUrl;
			}

			// 3. Check if current origin serves UMH API directly (same-origin umh-host mode)
			try {
				const res = await fetch('/api/v1/system/ping', {
					headers: { Accept: 'application/json' }
				});
				const ct = res.headers?.get?.('content-type') || '';
				if (res.ok && ct.includes('application/json')) {
					this.setBaseUrl('', false);
					return '';
				}
			} catch {
				// Same-origin API unreachable; resolve Worker hub code or /umh-config.json fallback
			}

			// 4. Resolve short hub code via Cloudflare Discovery Worker before falling back to /umh-config.json
			const cfg = await getStaticCfg();
			const savedCode = window.localStorage?.getItem?.(HUB_CODE_STORAGE_KEY)?.trim() || '';
			const workerUrl =
				window.localStorage?.getItem?.(DISCOVERY_WORKER_STORAGE_KEY)?.trim() ||
				cfg?.discovery_worker_url?.trim() ||
				'';
			const candidateCode = savedCode || cfg?.default_hub_code?.trim() || '';
			if (candidateCode && workerUrl) {
				const resolved = await this.resolveHubCodeViaWorker(candidateCode, workerUrl);
				if (resolved?.resolvedUrl) {
					this.setBaseUrl(resolved.resolvedUrl, false);
					return this.baseUrl;
				}
			}

			// 5. Fallback to static Cloudflare Pages discovery manifest (`/umh-config.json`)
			if (cfg?.default_api_url && cfg.default_api_url.trim()) {
				this.setBaseUrl(cfg.default_api_url, false);
				return this.baseUrl;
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
