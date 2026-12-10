/**
 * Typed REST API client for Zero-Trust Device Pairing Protocol (`FR-IAM-001`..`006`, `ADR-011`).
 */

import { api } from './client';
import type {
	InitiatePairingRequest,
	PairingChallengeResponse,
	ChallengeStatusResponse,
	VerifyCodeResponse,
	ApproveChallengeRequest,
	DevicesListResponse,
	EnrolledDevice,
	QuickConnectCreateResponse
} from '../types/pairing';

export class PairingApi {
	/**
	 * Initiates a new zero-trust pairing challenge generating 5-min TTL challenge and `XXXX-XXXX` short-code.
	 */
	async initiatePairingChallenge(req: InitiatePairingRequest): Promise<PairingChallengeResponse> {
		return api.post<PairingChallengeResponse>('/api/v1/pairing/challenges', req);
	}

	/**
	 * Polls the current state of an active pairing challenge.
	 */
	async pollChallengeStatus(challengeId: string): Promise<ChallengeStatusResponse> {
		return api.get<ChallengeStatusResponse>(
			`/api/v1/pairing/challenges/${encodeURIComponent(challengeId)}/status`
		);
	}

	/**
	 * Retrieves detailed challenge metadata.
	 */
	async getChallengeDetails(challengeId: string): Promise<PairingChallengeResponse> {
		return api.get<PairingChallengeResponse>(
			`/api/v1/pairing/challenges/${encodeURIComponent(challengeId)}`
		);
	}

	/**
	 * Verifies an 8-character `XXXX-XXXX` short-code with constant-time matching and 3-strike lockout defense.
	 */
	async verifyShortCode(shortCode: string): Promise<VerifyCodeResponse> {
		return api.post<VerifyCodeResponse>('/api/v1/pairing/verify-code', {
			short_code: shortCode.trim().toUpperCase()
		});
	}

	/**
	 * Approves a pending pairing challenge and enrolls device into EnrolledDeviceManager.
	 */
	async approveChallenge(
		challengeId: string,
		req?: ApproveChallengeRequest
	): Promise<unknown> {
		return api.post<unknown>(
			`/api/v1/pairing/challenges/${encodeURIComponent(challengeId)}/approve`,
			req ?? {}
		);
	}

	/**
	 * Rejects a pending pairing challenge.
	 */
	async rejectChallenge(challengeId: string): Promise<{ status: string; challenge_id: string }> {
		return api.post<{ status: string; challenge_id: string }>(
			`/api/v1/pairing/challenges/${encodeURIComponent(challengeId)}/reject`,
			{}
		);
	}

	/**
	 * Lists all enrolled devices.
	 */
	async listEnrolledDevices(): Promise<DevicesListResponse> {
		return api.get<DevicesListResponse>('/api/v1/devices');
	}

	/**
	 * Retrieves details of a specific enrolled device.
	 */
	async getEnrolledDevice(deviceId: string): Promise<EnrolledDevice> {
		return api.get<EnrolledDevice>(`/api/v1/devices/${encodeURIComponent(deviceId)}`);
	}

	/**
	 * Instantly revokes an enrolled device and terminates its active sessions within <= 2s.
	 */
	async revokeDevice(deviceId: string): Promise<{ status: string; device_id: string }> {
		return api.delete<{ status: string; device_id: string }>(
			`/api/v1/devices/${encodeURIComponent(deviceId)}`
		);
	}

	/**
	 * Creates a single-use 5-minute Quick-Connect code + `umh://connect?...` QR link for TV/mobile/desktop onboarding.
	 */
	async createQuickConnect(): Promise<QuickConnectCreateResponse> {
		return api.post<QuickConnectCreateResponse>('/api/v1/pairing/quick-connect', {});
	}
}

export const pairingApi = new PairingApi();
