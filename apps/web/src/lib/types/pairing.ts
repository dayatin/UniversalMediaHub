/**
 * Domain contracts for Device Pairing Protocol & Enrolled Devices (`FR-IAM-001`..`006`, `ADR-011`).
 */

export type DeviceRole = 'MediaConsumer' | 'StorageNode' | 'EdgeRelay' | 'AdminClient';

export interface InitiatePairingRequest {
	device_signing_public: string;
	device_agreement_public: string;
	device_name: string;
	requested_role: DeviceRole;
	client_nonce?: string | null;
}

export interface PairingChallengeResponse {
	challenge_id: string;
	short_code: string;
	qr_payload: string;
	device_fingerprint: string;
	hub_fingerprint: string;
	created_at_epoch_secs: number;
	expires_at_epoch_secs: number;
	remaining_secs: number;
}

export interface ChallengeStatusResponse {
	challenge_id: string;
	state: 'PendingApproval' | 'Approved' | 'Rejected' | 'Expired' | 'MaxAttemptsExceeded' | string;
	ticket?: unknown;
	is_approved: boolean;
	remaining_secs: number;
}

export interface VerifyCodeRequest {
	short_code: string;
}

export interface VerifyCodeResponse {
	challenge_id: string;
	device_name: string;
	device_fingerprint: string;
	requested_role: DeviceRole;
	is_valid: boolean;
}

export interface ApproveChallengeRequest {
	assigned_role?: DeviceRole;
	assigned_account_id?: string;
	granted_root_ids?: string[];
}

export interface EnrolledDevice {
	device_id: string;
	device_name: string;
	role: DeviceRole | string;
	visual_fingerprint: string;
	signing_public_hex: string;
	agreement_public_hex: string;
	enrolled_by_account_id: string;
	granted_root_ids: string[];
	enrolled_at_epoch_secs: number;
	last_seen_epoch_secs: number;
	is_revoked: boolean;
}

export interface DevicesListResponse {
	devices: EnrolledDevice[];
	total_count: number;
}

export interface QuickConnectCreateResponse {
	code: string;
	hub_url: string;
	connect_uri: string;
	username: string;
	remaining_secs: number;
	expires_at_epoch_secs: number;
}
