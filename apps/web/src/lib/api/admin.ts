/**
 * Typed REST API client for Administration Console endpoints (`FR-ADM-001`, `FR-ADM-002`, `FR-STM-004`, `FR-IAM-010`).
 */

import { api } from './client';
import type {
	AdminDashboardResponse,
	LiveTranscodeJobView,
	KillTranscodeResponse,
	TranscodeLimitsView,
	AuditRecord,
	AuditChainVerificationResult,
	AuditExportResponse,
	SystemMetricsSnapshot,
	ClearCachesResponse,
	SystemRestartResponse,
	AdminUserView,
	CreateAdminUserRequest,
	UpdateAdminUserRequest,
	DeleteAdminUserResponse
} from '../types/admin';

export class AdminApi {
	/**
	 * Retrieves comprehensive administrative dashboard telemetry (`FR-ADM-001`).
	 */
	async getDashboard(): Promise<AdminDashboardResponse> {
		return api.get<AdminDashboardResponse>('/api/v1/admin/dashboard');
	}

	/**
	 * Lists active and transcoding playback jobs (`FR-STM-004`).
	 */
	async listTranscodeJobs(): Promise<LiveTranscodeJobView[]> {
		return api.get<LiveTranscodeJobView[]>('/api/v1/admin/transcode/jobs');
	}

	/**
	 * Retrieves inspection details for a single active transcode job.
	 */
	async getTranscodeJob(sessionId: string): Promise<LiveTranscodeJobView> {
		return api.get<LiveTranscodeJobView>(
			`/api/v1/admin/transcode/jobs/${encodeURIComponent(sessionId)}`
		);
	}

	/**
	 * Immediately terminates an active transcode process, releasing concurrency slots and purging scratch storage (`FR-STM-004`).
	 */
	async killTranscodeJob(sessionId: string): Promise<KillTranscodeResponse> {
		return api.post<KillTranscodeResponse>(
			`/api/v1/admin/transcode/jobs/${encodeURIComponent(sessionId)}/kill`,
			{}
		);
	}

	/**
	 * Retrieves current transcode limits and host scratch disk utilization (`NFR-RES-001`, `NFR-RES-004`).
	 */
	async getTranscodeLimits(): Promise<TranscodeLimitsView> {
		return api.get<TranscodeLimitsView>('/api/v1/admin/transcode/limits');
	}

	/**
	 * Updates maximum concurrent video transcoding limit (clamped between 1 and 4 per NFR-RES-001).
	 */
	async updateTranscodeLimits(maxConcurrentTranscodes: number): Promise<TranscodeLimitsView> {
		return api.put<TranscodeLimitsView>('/api/v1/admin/transcode/limits', {
			max_concurrent_transcodes: maxConcurrentTranscodes
		});
	}

	/**
	 * Retrieves cryptographic BLAKE3 append-only audit log records (`FR-IAM-010`, `ADR-012`).
	 */
	async getAuditLogs(startSeq = 0, limit = 50): Promise<AuditRecord[]> {
		return api.get<AuditRecord[]>(
			`/api/v1/admin/audit/logs?start_seq=${startSeq}&limit=${limit}`
		);
	}

	/**
	 * Verifies mathematical integrity of the BLAKE3 hash-chained audit log (`H_n = BLAKE3(H_n-1 || CBOR_n)`).
	 */
	async verifyAuditLogs(): Promise<AuditChainVerificationResult> {
		return api.post<AuditChainVerificationResult>('/api/v1/admin/audit/verify', {});
	}

	/**
	 * Exports the audit chain with the Hub's Ed25519 signature over the head hash.
	 */
	async exportAuditLogs(): Promise<AuditExportResponse> {
		return api.post<AuditExportResponse>('/api/v1/admin/audit/export', {});
	}

	/**
	 * Retrieves live host metrics snapshot.
	 */
	async getMetrics(): Promise<SystemMetricsSnapshot> {
		return api.get<SystemMetricsSnapshot>('/api/v1/admin/system/metrics');
	}

	/**
	 * Purges idle sessions, expired pairing challenges, and ephemeral scratch disk storage (`FR-ADM-002`).
	 */
	async clearCaches(): Promise<ClearCachesResponse> {
		return api.post<ClearCachesResponse>('/api/v1/admin/system/caches/clear', {});
	}

	/**
	 * Schedules an orderly host daemon service restart (`FR-HOST-003`).
	 */
	async scheduleRestart(delaySecs = 5): Promise<SystemRestartResponse> {
		return api.post<SystemRestartResponse>('/api/v1/admin/system/restart', {
			delay_secs: delaySecs
		});
	}

	/**
	 * Lists all user accounts (SuperAdmin only).
	 */
	async listUsers(): Promise<AdminUserView[]> {
		return api.get<AdminUserView[]>('/api/v1/admin/users');
	}

	/**
	 * Creates a new account with an assigned RBAC role (SuperAdmin only).
	 */
	async createUser(payload: CreateAdminUserRequest): Promise<AdminUserView> {
		return api.post<AdminUserView>('/api/v1/admin/users', payload);
	}

	/**
	 * Updates an account's RBAC role or active/suspended status (SuperAdmin only).
	 */
	async updateUser(accountId: string, payload: UpdateAdminUserRequest): Promise<AdminUserView> {
		return api.put<AdminUserView>(
			`/api/v1/admin/users/${encodeURIComponent(accountId)}`,
			payload
		);
	}

	/**
	 * Resets an account's password administratively (SuperAdmin only).
	 */
	async resetUserPassword(accountId: string, newPassword: string): Promise<AdminUserView> {
		return api.post<AdminUserView>(
			`/api/v1/admin/users/${encodeURIComponent(accountId)}/reset-password`,
			{ new_password: newPassword }
		);
	}

	/**
	 * Deletes an account permanently and revokes active sessions (SuperAdmin only).
	 */
	async deleteUser(accountId: string): Promise<DeleteAdminUserResponse> {
		return api.delete<DeleteAdminUserResponse>(
			`/api/v1/admin/users/${encodeURIComponent(accountId)}`
		);
	}
}

export const adminApi = new AdminApi();
