/**
 * Authentication and Identity Domain Types for Universal Media Hub (UMH).
 * Conforms to FR-IAM-001, FR-IAM-002, FR-IAM-003, FR-IAM-008, NFR-SEC-001, NFR-SEC-003.
 */

export type AccountRole = 'SuperAdmin' | 'HostAdmin' | 'StandardUser' | 'Guest';

export interface Profile {
	id: string;
	name: string;
	avatar_url?: string | null;
	is_admin: boolean;
	has_pin: boolean;
	max_age_rating?: number | null;
	created_at?: string;
}

export interface Account {
	id: string;
	username: string;
	role: AccountRole;
	profiles: Profile[];
	created_at?: string;
}

export interface TokenPair {
	access_token: string;
	refresh_token: string;
	token_type: string;
	expires_in: number;
}

export interface AuthSession {
	account: Account;
	active_profile: Profile;
	tokens: TokenPair;
}

export interface BootstrapRequest {
	token: string;
	username: string;
	password: string;
	profile_name?: string;
}

export interface LoginRequest {
	username: string;
	password: string;
	device_name?: string;
	client_type?: string;
}

export interface SwitchProfileRequest {
	profile_id: string;
	pin?: string;
}

export interface ApiError {
	code: string;
	message: string;
	details?: unknown;
}

export interface ApiErrorResponse {
	error: ApiError;
}
