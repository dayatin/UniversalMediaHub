/**
 * Storage Studio REST API client wrappers.
 * Conforms to FR-STR-001, FR-STR-002, FR-STR-005, FR-STR-007.
 */

import { api } from './client';
import type {
	EnrollRootRequest,
	StorageRootProbeResult,
	StorageRootView,
	StorageTelemetrySummary,
	StorageAnalyticsResponse,
	UpdateRootRequest,
	RootAclGrant,
	UpsertRootAclRequest,
	AclPrincipalType,
	HostBrowseResponse
} from '$lib/types/storage';

export const storageApi = {
	/**
	 * Lists all enrolled storage roots.
	 */
	async listRoots(): Promise<StorageRootView[]> {
		return api.get<StorageRootView[]>('/api/v1/storage/roots');
	},

	/**
	 * Retrieves metadata and status for a single storage root.
	 */
	async getRoot(rootId: string): Promise<StorageRootView> {
		return api.get<StorageRootView>(`/api/v1/storage/roots/${encodeURIComponent(rootId)}`);
	},

	/**
	 * Enrolls a new storage root directory (admin only).
	 */
	async enrollRoot(data: EnrollRootRequest): Promise<StorageRootView> {
		return api.post<StorageRootView>('/api/v1/storage/roots', data);
	},

	/**
	 * Updates an enrolled storage root configuration (admin only).
	 */
	async updateRoot(rootId: string, data: UpdateRootRequest): Promise<StorageRootView> {
		return api.put<StorageRootView>(`/api/v1/storage/roots/${encodeURIComponent(rootId)}`, data);
	},

	/**
	 * Unenrolls/unmounts a storage root from the VFS (admin only).
	 */
	async unmountRoot(rootId: string): Promise<{ unmounted: boolean; root_id: string; message: string }> {
		return api.delete<{ unmounted: boolean; root_id: string; message: string }>(
			`/api/v1/storage/roots/${encodeURIComponent(rootId)}`
		);
	},

	/**
	 * Runs a real-time accessibility and capacity health probe against the root.
	 */
	async probeRoot(rootId: string): Promise<StorageRootProbeResult> {
		return api.post<StorageRootProbeResult>(
			`/api/v1/storage/roots/${encodeURIComponent(rootId)}/probe`
		);
	},

	/**
	 * Retrieves system-wide storage telemetry summary.
	 */
	async getTelemetry(): Promise<StorageTelemetrySummary> {
		return api.get<StorageTelemetrySummary>('/api/v1/storage/telemetry');
	},

	/**
	 * Retrieves cached physical OS volume stats, category breakdown, largest files, and duplicate candidates.
	 */
	async getAnalytics(refresh = false): Promise<StorageAnalyticsResponse> {
		const suffix = refresh ? '?refresh=true' : '';
		return api.get<StorageAnalyticsResponse>(`/api/v1/storage/analytics${suffix}`);
	},

	/**
	 * Forces a synchronous rebuild of cached Storage Analytics.
	 */
	async refreshAnalytics(): Promise<StorageAnalyticsResponse> {
		return api.post<StorageAnalyticsResponse>('/api/v1/storage/analytics/refresh');
	},

	/**
	 * Lists all ACL grants configured for a storage root (SuperAdmin only).
	 */
	async listRootAcls(rootId: string): Promise<RootAclGrant[]> {
		return api.get<RootAclGrant[]>(`/api/v1/storage/roots/${encodeURIComponent(rootId)}/acl`);
	},

	/**
	 * Upserts a principal ACL grant on a storage root (SuperAdmin only).
	 */
	async upsertRootAcl(rootId: string, data: UpsertRootAclRequest): Promise<RootAclGrant> {
		return api.put<RootAclGrant>(`/api/v1/storage/roots/${encodeURIComponent(rootId)}/acl`, data);
	},

	/**
	 * Deletes an ACL grant from a storage root (SuperAdmin only).
	 */
	async deleteRootAcl(
		rootId: string,
		principalType: AclPrincipalType,
		principalId: string
	): Promise<{ root_id: string; deleted: boolean }> {
		return api.delete<{ root_id: string; deleted: boolean }>(
			`/api/v1/storage/roots/${encodeURIComponent(rootId)}/acl/${encodeURIComponent(principalType)}/${encodeURIComponent(principalId)}`
		);
	},

	/**
	 * Lists safe OS drives, quick library folders, or child directories on the host (Admin only).
	 */
	async browseHost(path?: string): Promise<HostBrowseResponse> {
		const q = path && path.trim().length > 0 ? `?path=${encodeURIComponent(path.trim())}` : '';
		return api.get<HostBrowseResponse>(`/api/v1/storage/browse-host${q}`);
	}
};
