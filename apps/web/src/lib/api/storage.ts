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
	UpdateRootRequest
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
	}
};
