/**
 * Svelte 5 Runes Reactive Authentication & Session Store.
 * Conforms to FR-IAM-001, FR-IAM-002, FR-IAM-003, FR-IAM-008, NFR-SEC-001, NFR-SEC-003.
 */

import { api } from '$lib/api/client';
import { authApi } from '$lib/api/auth';
import { wsClient } from '$lib/api/ws';
import { mediaStore } from './media.svelte';
import type { Account, AuthSession, BootstrapRequest, LoginRequest, Profile, SwitchProfileRequest } from '$lib/types/auth';

const STORAGE_KEY_ACCESS = 'umh_access_token';
const STORAGE_KEY_REFRESH = 'umh_refresh_token';

function isAdminRole(role?: string | null): boolean {
	return (
		role === 'SuperAdmin' ||
		role === 'super_admin' ||
		role === 'HostAdmin' ||
		role === 'host_admin'
	);
}

function isSuperAdminRole(role?: string | null): boolean {
	return role === 'SuperAdmin' || role === 'super_admin';
}

function defaultProfileForAccount(account: Account): Profile {
	return {
		id: `prof_default_${account.id}`,
		name: account.username,
		is_admin: isAdminRole(account.role),
		has_pin: false
	};
}

class AuthStore {
	account = $state<Account | null>(null);
	activeProfile = $state<Profile | null>(null);
	accessToken = $state<string | null>(null);
	refreshToken = $state<string | null>(null);
	isLoading = $state<boolean>(false);
	isInitialized = $state<boolean>(false);
	bootstrapPending = $state<boolean>(true);
	error = $state<string | null>(null);

	isAuthenticated = $derived<boolean>(this.account !== null && this.accessToken !== null);
	isSuperAdmin = $derived<boolean>(isSuperAdminRole(this.account?.role));
	isAdmin = $derived<boolean>(isAdminRole(this.account?.role));

	constructor() {
		// Listen for background token refreshes from ApiClient
		api.onTokenChange((tokens) => {
			if (tokens) {
				this.accessToken = tokens.access_token;
				this.refreshToken = tokens.refresh_token;
				this.saveTokens(tokens.access_token, tokens.refresh_token);
				wsClient.setToken(tokens.access_token);
			} else {
				this.clearSession();
			}
		});

		// Listen for WebSocket instant revocation
		wsClient.onStatusChange((status) => {
			if (status.state === 'revoked') {
				this.clearSession();
			}
		});
	}

	public async init() {
		if (this.isInitialized) return;
		this.isLoading = true;
		this.error = null;

		try {
			try {
				const status = await authApi.getBootstrapStatus();
				this.bootstrapPending = Boolean(status.bootstrap_pending);
			} catch {
				// Default true if server probe unavailable
			}

			if (typeof window !== 'undefined') {
				const storedAccess = localStorage.getItem(STORAGE_KEY_ACCESS);
				const storedRefresh = localStorage.getItem(STORAGE_KEY_REFRESH);

				if (storedAccess && storedRefresh) {
					this.accessToken = storedAccess;
					this.refreshToken = storedRefresh;
					api.setTokens({ accessToken: storedAccess, refreshToken: storedRefresh });
					wsClient.setToken(storedAccess);
					wsClient.connect();

					try {
						const me = await authApi.getMe();
						this.account = me.account;
						this.activeProfile = me.active_profile ?? defaultProfileForAccount(me.account);
						mediaStore.setActiveProfile(this.activeProfile?.id ?? null, me.account.id);
					} catch {
						// Token might be expired; ApiClient auto-refresh will attempt to refresh
					}
				}
			}
		} finally {
			this.isLoading = false;
			this.isInitialized = true;
		}
	}

	public async bootstrap(data: BootstrapRequest): Promise<AuthSession> {
		this.isLoading = true;
		this.error = null;
		try {
			const res = (await authApi.bootstrap(data)) as unknown as Partial<AuthSession>;
			this.bootstrapPending = false;
			if (res && res.tokens?.access_token) {
				const session: AuthSession = {
					account: res.account!,
					active_profile: res.active_profile ?? defaultProfileForAccount(res.account!),
					tokens: res.tokens
				};
				this.setSession(session);
				return session;
			}
			// Backend /bootstrap creates the SuperAdmin account; follow up with /login to obtain session tokens
			return await this.login({
				username: data.username,
				password: data.password
			});
		} catch (err: any) {
			if (
				err?.code === 'BOOTSTRAP_ALREADY_COMPLETED' ||
				(typeof err?.message === 'string' && err.message.toLowerCase().includes('already been completed'))
			) {
				this.bootstrapPending = false;
			}
			this.error = err.message || 'Bootstrap setup failed';
			throw err;
		} finally {
			this.isLoading = false;
		}
	}

	public async login(data: LoginRequest): Promise<AuthSession> {
		this.isLoading = true;
		this.error = null;
		try {
			const res = (await authApi.login(data)) as unknown as any;
			if (res && res.tokens?.access_token) {
				const session: AuthSession = {
					account: res.account,
					active_profile: res.active_profile ?? defaultProfileForAccount(res.account),
					tokens: res.tokens
				};
				this.setSession(session);
				return session;
			}

			// Backend /login returns a flat TokenPair object; hydrate /auth/me to get account & profile
			const tokens = {
				access_token: res.access_token,
				refresh_token: res.refresh_token,
				token_type: res.token_type ?? 'Bearer',
				expires_in: res.expires_in ?? 900
			};
			api.setTokens({
				accessToken: tokens.access_token,
				refreshToken: tokens.refresh_token
			});
			const me = await authApi.getMe();
			const session: AuthSession = {
				account: me.account,
				active_profile: me.active_profile ?? defaultProfileForAccount(me.account),
				tokens
			};
			this.setSession(session);
			return session;
		} catch (err: any) {
			this.error = err.message || 'Login failed';
			throw err;
		} finally {
			this.isLoading = false;
		}
	}

	public async switchProfile(data: SwitchProfileRequest): Promise<AuthSession> {
		this.isLoading = true;
		this.error = null;
		try {
			const session = await authApi.switchProfile(data);
			if (session.tokens?.access_token) {
				this.setSession(session);
			} else {
				this.activeProfile = session.active_profile;
				mediaStore.setActiveProfile(session.active_profile?.id ?? null, this.account?.id ?? null);
			}
			return session;
		} catch (err: any) {
			this.error = err.message || 'Profile switch failed';
			throw err;
		} finally {
			this.isLoading = false;
		}
	}

	public async logout(): Promise<void> {
		this.isLoading = true;
		try {
			await authApi.logout();
		} catch {
			// Best-effort logout on host
		} finally {
			this.clearSession();
			this.isLoading = false;
		}
	}

	public clearSession() {
		this.account = null;
		this.activeProfile = null;
		this.accessToken = null;
		this.refreshToken = null;
		this.error = null;

		api.setTokens({ accessToken: null, refreshToken: null });
		wsClient.setToken(null);
		wsClient.disconnect();
		mediaStore.setActiveProfile(null, null);

		if (typeof window !== 'undefined') {
			localStorage.removeItem(STORAGE_KEY_ACCESS);
			localStorage.removeItem(STORAGE_KEY_REFRESH);
		}
	}

	private setSession(session: AuthSession) {
		this.account = session.account;
		this.activeProfile = session.active_profile;
		this.accessToken = session.tokens.access_token;
		this.refreshToken = session.tokens.refresh_token;
		this.bootstrapPending = false;
		this.error = null;

		api.setTokens({
			accessToken: session.tokens.access_token,
			refreshToken: session.tokens.refresh_token
		});

		wsClient.setToken(session.tokens.access_token);
		wsClient.connect();
		mediaStore.setActiveProfile(session.active_profile?.id ?? null, session.account.id);
		this.saveTokens(session.tokens.access_token, session.tokens.refresh_token);
	}

	private saveTokens(access: string, refresh: string) {
		if (typeof window !== 'undefined') {
			try {
				localStorage.setItem(STORAGE_KEY_ACCESS, access);
				localStorage.setItem(STORAGE_KEY_REFRESH, refresh);
			} catch {
				// Local storage quota or restricted mode
			}
		}
	}
}

export const auth = new AuthStore();
