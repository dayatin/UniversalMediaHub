/**
 * Authentication and Identity API Endpoints.
 * Conforms to FR-IAM-001, FR-IAM-002, FR-IAM-003, FR-IAM-008.
 */

import { api } from './client';
import type {
	AuthSession,
	BootstrapRequest,
	LoginRequest,
	SwitchProfileRequest,
	TokenPair
} from '$lib/types/auth';

export const authApi = {
	/**
	 * Queries whether first-run setup bootstrap is still pending on the host.
	 */
	getBootstrapStatus(): Promise<{ bootstrap_pending: boolean }> {
		return api.get<{ bootstrap_pending: boolean }>('/api/v1/auth/bootstrap/status');
	},

	/**
	 * Redeems a single-use bootstrap token to create the primary SuperAdmin account and master profile.
	 */
	bootstrap(data: BootstrapRequest): Promise<AuthSession> {
		return api.post<AuthSession>('/api/v1/auth/bootstrap', data);
	},

	/**
	 * Authenticates an account with username and password, returning account info and dual session tokens.
	 */
	login(data: LoginRequest): Promise<AuthSession> {
		return api.post<AuthSession>('/api/v1/auth/login', {
			device_name: 'Web Browser',
			client_type: 'Web',
			...data
		});
	},

	/**
	 * Manually refreshes an access token using a valid refresh token.
	 */
	refresh(refreshToken: string): Promise<TokenPair> {
		return api.post<TokenPair>('/api/v1/auth/refresh', { refresh_token: refreshToken });
	},

	/**
	 * Logs out the current session and revokes the active refresh token.
	 */
	logout(): Promise<void> {
		return api.post<void>('/api/v1/auth/logout');
	},

	/**
	 * Retrieves the current authenticated session claims and active profile.
	 */
	getMe(): Promise<AuthSession> {
		return api.get<AuthSession>('/api/v1/auth/me');
	},

	/**
	 * Switches the active profile within the authenticated account, validating optional Argon2id PIN.
	 */
	switchProfile(data: SwitchProfileRequest): Promise<AuthSession> {
		return api.post<AuthSession>('/api/v1/auth/profile/switch', data);
	},

	/**
	 * Lists all active sessions for the authenticated account.
	 */
	listSessions(): Promise<unknown[]> {
		return api.get<unknown[]>('/api/v1/auth/sessions');
	},

	/**
	 * Revokes a specific session by ID.
	 */
	revokeSession(sessionId: string): Promise<void> {
		return api.post<void>('/api/v1/auth/sessions/revoke', { session_id: sessionId });
	}
};
