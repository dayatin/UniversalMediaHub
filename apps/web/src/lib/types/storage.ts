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
	physical_volume_key?: string | null;
	physical_total_bytes?: number;
	physical_used_bytes?: number;
	physical_available_bytes?: number;
	versioning_enabled: boolean;
	node_id?: string | null;
	node_name?: string | null;
	is_remote?: boolean;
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
	physical_volumes_count?: number;
	physical_capacity_bytes?: number;
	physical_used_bytes?: number;
	physical_available_bytes?: number;
}

export interface PhysicalVolumeAnalytics {
	volume_key: string;
	total_bytes: number;
	used_bytes: number;
	available_bytes: number;
	usage_percentage: number;
	root_ids: string[];
}

export interface RootAnalyticsSummary {
	root_id: string;
	name: string;
	canonical_host_path: string;
	access_mode: StorageAccessMode;
	status: StorageRootStatus;
	physical_volume_key?: string | null;
	physical_total_bytes: number;
	physical_used_bytes: number;
	physical_available_bytes: number;
	quota_bytes?: number | null;
	tree_used_bytes: number;
	file_count: number;
	dir_count: number;
}

export interface CategoryBreakdownItem {
	category: string;
	label: string;
	bytes: number;
	file_count: number;
	percentage: number;
}

export interface LargestFileEntry {
	root_id: string;
	root_name: string;
	path: string;
	name: string;
	size_bytes: number;
	category: string;
	mime_type?: string | null;
	modified_epoch_secs: number;
}

export interface DuplicateFileRef {
	root_id: string;
	root_name: string;
	path: string;
	name: string;
}

export interface DuplicateClusterSummary {
	blake3_hash: string;
	size_bytes: number;
	reclaimable_bytes: number;
	files: DuplicateFileRef[];
}

export interface StorageAnalyticsTotals {
	total_roots: number;
	physical_volumes_count: number;
	physical_total_bytes: number;
	physical_used_bytes: number;
	physical_available_bytes: number;
	tree_used_bytes: number;
	total_files: number;
	total_dirs: number;
	duplicate_groups: number;
	duplicate_files: number;
	reclaimable_bytes: number;
}

export interface StorageAnalyticsResponse {
	generated_at_epoch_secs: number;
	cache_hit: boolean;
	compute_ms: number;
	summary: StorageAnalyticsTotals;
	physical_volumes: PhysicalVolumeAnalytics[];
	roots: RootAnalyticsSummary[];
	categories: CategoryBreakdownItem[];
	largest_files: LargestFileEntry[];
	duplicate_candidates: DuplicateClusterSummary[];
}

export type AclPrincipalType = 'account' | 'role';
export type AclPermission = 'none' | 'read_only' | 'read_write';

export interface RootAclGrant {
	grant_id: string;
	root_id: string;
	principal_type: AclPrincipalType;
	principal_id: string;
	permission: AclPermission;
	created_at: number;
	updated_at: number;
}

export interface UpsertRootAclRequest {
	principal_type: AclPrincipalType;
	principal_id: string;
	permission: AclPermission;
}

export interface HostBrowseEntry {
	name: string;
	path: string;
	is_drive_root: boolean;
	is_forbidden: boolean;
}

export interface HostBrowseResponse {
	current_path: string | null;
	parent_path: string | null;
	can_enroll_current: boolean;
	entries: HostBrowseEntry[];
}
