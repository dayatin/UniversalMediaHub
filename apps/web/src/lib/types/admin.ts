/**
 * Domain contracts for Administration Console, Transcode Supervisor, and BLAKE3 Audit Logging.
 * Conforms to FR-ADM-001, FR-ADM-002, FR-STM-004, FR-IAM-010, NFR-RES-001, NFR-RES-004.
 */

export interface AdminSystemSummary {
	node_role: string;
	version: string;
	uptime_secs: number;
	cpu_usage_pct: number;
	memory_used_mb: number;
	memory_total_mb: number;
}

export interface AdminStreamingSummary {
	total_active_sessions: number;
	transcoding_sessions: number;
	direct_play_sessions: number;
	direct_stream_sessions: number;
	max_concurrent_transcodes: number;
}

export interface AdminStorageSummary {
	total_roots: number;
	active_roots: number;
	degraded_or_offline_roots: number;
	total_used_bytes: number;
	total_available_bytes: number;
}

export interface AdminUsersSummary {
	total_accounts: number;
	total_enrolled_devices: number;
	active_session_tokens: number;
}

export interface AdminAiSummary {
	available: boolean;
	consent_granted: boolean;
}

export interface AdminDashboardResponse {
	system: AdminSystemSummary;
	streaming: AdminStreamingSummary;
	storage: AdminStorageSummary;
	users: AdminUsersSummary;
	ai: AdminAiSummary;
	active_ws_connections: number;
}

export interface LiveTranscodeJobView {
	session_id: string;
	media_id: string;
	version_id: string;
	profile_id: string;
	device_id: string;
	client_platform: string;
	decision: string;
	state: string;
	elapsed_secs: number;
	current_position_secs: number;
	duration_secs: number;
	bitrate_kbps: number;
	transcode_task_id?: string | null;
	scratch_bytes_used: number;
	is_transcoding: boolean;
}

export interface KillTranscodeResponse {
	session_id: string;
	terminated: boolean;
	scratch_bytes_reclaimed: number;
}

export interface TranscodeLimitsView {
	max_concurrent_transcodes: number;
	active_transcode_count: number;
	max_total_scratch_bytes: number;
	current_scratch_bytes_used: number;
	cpu_4k_prohibited: boolean;
}

export interface UpdateTranscodeLimitsRequest {
	max_concurrent_transcodes: number;
}

export interface AuditActorAccount {
	Account: {
		account_id: string;
		profile_id?: string | null;
	};
}

export interface AuditRecord {
	seq: number;
	timestamp_ms: number;
	prev_hash_hex: string;
	record_hash_hex: string;
	actor: AuditActorAccount | string | unknown;
	event_type: string;
	resource_urn: string;
	client_ctx?: {
		client_ip: string;
		device_fingerprint?: string | null;
		connection_tier: string;
	};
	outcome: 'Success' | 'Denied' | 'Failed' | string;
	details_json: string;
}

export interface AuditChainVerificationResult {
	is_valid: boolean;
	total_records_evaluated: number;
	broken_at_seq?: number | null;
	error_message?: string | null;
}

export interface AuditExportResponse {
	host_id: string;
	total_records: number;
	head_hash_hex: string;
	hub_signature_hex: string;
	records: AuditRecord[];
}

export interface SystemMetricsSnapshot {
	uptime_secs: number;
	cpu_usage_pct: number;
	memory_used_mb: number;
	memory_total_mb: number;
	scratch_bytes_used: number;
	active_streams: number;
	active_ws_connections: number;
	total_storage_used_bytes: number;
}

export interface ClearCachesResponse {
	pruned_streaming_sessions: number;
	cleared_scratch_bytes: number;
	expired_pairing_challenges_cleared: number;
}

export interface SystemRestartResponse {
	status: string;
	delay_secs: number;
	message: string;
}

export type AdminUserRole = 'super_admin' | 'host_admin' | 'standard_user' | 'guest_user';
export type AdminUserStatus = 'active' | 'suspended';

export interface AdminUserView {
	id: string;
	username: string;
	role: AdminUserRole;
	status: AdminUserStatus;
	mfa_enabled: boolean;
	created_at: number;
	updated_at: number;
	profile_count: number;
	active_sessions: number;
}

export interface CreateAdminUserRequest {
	username: string;
	password: string;
	role: AdminUserRole;
	profile_name?: string;
}

export interface UpdateAdminUserRequest {
	role?: AdminUserRole;
	status?: AdminUserStatus;
}

export interface AdminResetPasswordRequest {
	new_password: string;
}

export interface DeleteAdminUserResponse {
	account_id: string;
	deleted: boolean;
}
