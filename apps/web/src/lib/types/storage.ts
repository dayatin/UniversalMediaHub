/**
 * Storage Studio domain models and request/response contracts.
 * Conforms to FR-STR-001, FR-STR-002, FR-STR-005, FR-STR-006, FR-STR-007, NFR-SEC-001, NFR-SEC-004.
 */

export type StorageRootStatus =
	| 'Active'
	| 'Syncing'
	| 'Degraded'
	| 'Suspended'
	| 'Offline'
	| 'ReadOnlyLocked'
	| 'Revoked';

export type StorageClass =
	| 'FastNvme'
	| 'LocalDisk'
	| 'RemovableUsb'
	| 'NetworkShare'
	| 'OpticalMedia'
	| 'EphemeralScratch';

export type StorageAccessMode = 'ReadOnly' | 'ReadWrite';

export interface StorageRootView {
	root_id: string;
	name: string;
	host_device_id: string;
	canonical_host_path: string;
	storage_class: StorageClass;
	access_mode: StorageAccessMode;
	status: StorageRootStatus;
	quota_bytes?: number | null;
	used_bytes: number;
	available_bytes: number;
	total_bytes: number;
	usage_percentage: number;
	versioning_enabled: boolean;
	created_at: number;
	updated_at: number;
}

export interface EnrollRootRequest {
	name: string;
	path: string;
	storage_class?: StorageClass;
	access_mode?: StorageAccessMode;
	quota_bytes?: number | null;
	versioning_enabled?: boolean;
}

export interface UpdateRootRequest {
	name?: string;
	access_mode?: StorageAccessMode;
	status?: StorageRootStatus;
	quota_bytes?: number | null;
	versioning_enabled?: boolean;
}

export interface StorageRootProbeResult {
	root_id: string;
	accessible: boolean;
	status: StorageRootStatus;
	used_bytes: number;
	available_bytes: number;
	total_bytes: number;
	latency_ms: number;
	message: string;
}

export interface StorageTelemetrySummary {
	total_roots: number;
	active_roots: number;
	offline_roots: number;
	degraded_roots: number;
	read_only_roots: number;
	total_capacity_bytes: number;
	total_used_bytes: number;
	total_available_bytes: number;
}
