import { describe, it, expect, vi, beforeEach } from 'vitest';
import { adminStore } from '../src/lib/stores/admin.svelte';
import { adminApi } from '../src/lib/api/admin';
import { api } from '../src/lib/api/client';
import type {
	AdminDashboardResponse,
	LiveTranscodeJobView,
	TranscodeLimitsView,
	AuditRecord,
	AuditChainVerificationResult,
	ClearCachesResponse,
	SystemRestartResponse,
	AdminUserView,
	DeleteAdminUserResponse
} from '../src/lib/types/admin';

const mockDashboard: AdminDashboardResponse = {
	system: {
		node_role: 'PrimaryHub',
		version: '0.1.0',
		uptime_secs: 36000,
		cpu_usage_pct: 14.5,
		memory_used_mb: 85,
		memory_total_mb: 16384
	},
	streaming: {
		total_active_sessions: 3,
		transcoding_sessions: 1,
		direct_play_sessions: 1,
		direct_stream_sessions: 1,
		max_concurrent_transcodes: 2
	},
	storage: {
		total_roots: 4,
		active_roots: 4,
		degraded_or_offline_roots: 0,
		total_used_bytes: 500000000000,
		total_available_bytes: 1500000000000
	},
	users: {
		total_accounts: 2,
		total_enrolled_devices: 3,
		active_session_tokens: 3
	},
	ai: {
		available: true,
		consent_granted: false
	},
	active_ws_connections: 4
};

const mockJobs: LiveTranscodeJobView[] = [
	{
		session_id: 'sess-1',
		media_id: 'mov-1',
		version_id: 'v-1',
		profile_id: 'prof-1',
		device_id: 'dev-1',
		client_platform: 'WebBrowser',
		decision: 'FullTranscode',
		state: 'Active',
		elapsed_secs: 120,
		current_position_secs: 120,
		duration_secs: 7200,
		bitrate_kbps: 4500,
		scratch_bytes_used: 128000000,
		is_transcoding: true
	},
	{
		session_id: 'sess-2',
		media_id: 'mov-2',
		version_id: 'v-2',
		profile_id: 'prof-1',
		device_id: 'dev-2',
		client_platform: 'SmartTV',
		decision: 'DirectPlay',
		state: 'Active',
		elapsed_secs: 450,
		current_position_secs: 450,
		duration_secs: 3600,
		bitrate_kbps: 18000,
		scratch_bytes_used: 0,
		is_transcoding: false
	}
];

const mockAuditLogs: AuditRecord[] = [
	{
		seq: 1,
		timestamp_ms: 1700000000000,
		prev_hash_hex: '0000000000000000000000000000000000000000000000000000000000000000',
		record_hash_hex: 'abcdef1234567890abcdef1234567890abcdef1234567890abcdef1234567890',
		actor: { Account: { account_id: 'acc-admin' } },
		event_type: 'AuthLogin',
		resource_urn: 'urn:umh:auth:login',
		outcome: 'Success',
		details_json: '{}'
	},
	{
		seq: 2,
		timestamp_ms: 1700000005000,
		prev_hash_hex: 'abcdef1234567890abcdef1234567890abcdef1234567890abcdef1234567890',
		record_hash_hex: '123456abcdef7890123456abcdef7890123456abcdef7890123456abcdef7890',
		actor: { Account: { account_id: 'acc-admin' } },
		event_type: 'StorageRootEnrolled',
		resource_urn: 'urn:umh:storage:root:1',
		outcome: 'Success',
		details_json: '{"path":"/media/library"}'
	}
];

describe('Admin Store & Transcode Supervisor (Subphase 2.2.8)', () => {
	beforeEach(() => {
		adminStore.dashboard = null;
		adminStore.transcodeJobs = [];
		adminStore.transcodeLimits = null;
		adminStore.auditLogs = [];
		adminStore.verificationResult = null;
		adminStore.auditSearchQuery = '';
	});

	it('calculates activeTranscodeCount derived property correctly', () => {
		adminStore.transcodeJobs = mockJobs;
		expect(adminStore.activeTranscodeCount).toBe(1);
	});

	it('filters audit records accurately by search query', () => {
		adminStore.auditLogs = mockAuditLogs;

		adminStore.auditSearchQuery = 'Storage';
		expect(adminStore.filteredAuditLogs.length).toBe(1);
		expect(adminStore.filteredAuditLogs[0].seq).toBe(2);

		adminStore.auditSearchQuery = 'login';
		expect(adminStore.filteredAuditLogs.length).toBe(1);
		expect(adminStore.filteredAuditLogs[0].seq).toBe(1);

		adminStore.auditSearchQuery = 'nonexistent';
		expect(adminStore.filteredAuditLogs.length).toBe(0);
	});

	it('loads all admin data and sets initial slider value', async () => {
		const dashSpy = vi.spyOn(adminApi, 'getDashboard').mockResolvedValue(mockDashboard);
		const jobsSpy = vi.spyOn(adminApi, 'listTranscodeJobs').mockResolvedValue(mockJobs);
		const limitsSpy = vi.spyOn(adminApi, 'getTranscodeLimits').mockResolvedValue({
			max_concurrent_transcodes: 3,
			active_transcode_count: 1,
			max_total_scratch_bytes: 4294967296,
			current_scratch_bytes_used: 128000000,
			cpu_4k_prohibited: true
		});
		const logsSpy = vi.spyOn(adminApi, 'getAuditLogs').mockResolvedValue(mockAuditLogs);

		await adminStore.loadAll();

		expect(adminStore.dashboard).toEqual(mockDashboard);
		expect(adminStore.transcodeJobs.length).toBe(2);
		expect(adminStore.transcodeLimits?.max_concurrent_transcodes).toBe(3);
		expect(adminStore.concurrencySliderValue).toBe(3);
		expect(adminStore.auditLogs.length).toBe(2);

		dashSpy.mockRestore();
		jobsSpy.mockRestore();
		limitsSpy.mockRestore();
		logsSpy.mockRestore();
	});

	it('kills an active transcode job and reclaims resources', async () => {
		const killSpy = vi.spyOn(adminApi, 'killTranscodeJob').mockResolvedValue({
			session_id: 'sess-1',
			terminated: true,
			scratch_bytes_reclaimed: 128000000
		});
		const listSpy = vi.spyOn(adminApi, 'listTranscodeJobs').mockResolvedValue([]);

		await adminStore.killJob('sess-1');
		expect(killSpy).toHaveBeenCalledWith('sess-1');
		expect(listSpy).toHaveBeenCalled();
		expect(adminStore.transcodeJobs.length).toBe(0);

		killSpy.mockRestore();
		listSpy.mockRestore();
	});

	it('verifies BLAKE3 audit hash chain mathematical validity', async () => {
		const verifySpy = vi.spyOn(adminApi, 'verifyAuditLogs').mockResolvedValue({
			is_valid: true,
			total_records_evaluated: 2
		});

		await adminStore.verifyAuditChain();
		expect(verifySpy).toHaveBeenCalled();
		expect(adminStore.verificationResult?.is_valid).toBe(true);

		verifySpy.mockRestore();
	});
});

describe('Admin REST API Client (Subphase 2.2.8)', () => {
	it('calls GET /api/v1/admin/dashboard', async () => {
		const spy = vi.spyOn(api, 'get').mockResolvedValue(mockDashboard);
		const res = await adminApi.getDashboard();
		expect(spy).toHaveBeenCalledWith('/api/v1/admin/dashboard');
		expect(res.system.node_role).toBe('PrimaryHub');
		spy.mockRestore();
	});

	it('calls GET and PUT /api/v1/admin/transcode/limits', async () => {
		const getSpy = vi.spyOn(api, 'get').mockResolvedValue({
			max_concurrent_transcodes: 2,
			active_transcode_count: 1,
			max_total_scratch_bytes: 4294967296,
			current_scratch_bytes_used: 1000000,
			cpu_4k_prohibited: true
		} as TranscodeLimitsView);

		const putSpy = vi.spyOn(api, 'put').mockResolvedValue({
			max_concurrent_transcodes: 4,
			active_transcode_count: 1,
			max_total_scratch_bytes: 4294967296,
			current_scratch_bytes_used: 1000000,
			cpu_4k_prohibited: true
		} as TranscodeLimitsView);

		const limits = await adminApi.getTranscodeLimits();
		expect(getSpy).toHaveBeenCalledWith('/api/v1/admin/transcode/limits');
		expect(limits.max_concurrent_transcodes).toBe(2);

		const updated = await adminApi.updateTranscodeLimits(4);
		expect(putSpy).toHaveBeenCalledWith('/api/v1/admin/transcode/limits', {
			max_concurrent_transcodes: 4
		});
		expect(updated.max_concurrent_transcodes).toBe(4);

		getSpy.mockRestore();
		putSpy.mockRestore();
	});

	it('calls POST /api/v1/admin/system/caches/clear', async () => {
		const spy = vi.spyOn(api, 'post').mockResolvedValue({
			pruned_streaming_sessions: 2,
			cleared_scratch_bytes: 256000000,
			expired_pairing_challenges_cleared: 1
		} as ClearCachesResponse);

		const res = await adminApi.clearCaches();
		expect(spy).toHaveBeenCalledWith('/api/v1/admin/system/caches/clear', {});
		expect(res.pruned_streaming_sessions).toBe(2);
		expect(res.cleared_scratch_bytes).toBe(256000000);

		spy.mockRestore();
	});

	it('calls POST /api/v1/admin/system/restart', async () => {
		const spy = vi.spyOn(api, 'post').mockResolvedValue({
			status: 'scheduled',
			delay_secs: 5,
			message: 'Restart scheduled in 5 seconds'
		} as SystemRestartResponse);

		const res = await adminApi.scheduleRestart(5);
		expect(spy).toHaveBeenCalledWith('/api/v1/admin/system/restart', { delay_secs: 5 });
		expect(res.delay_secs).toBe(5);

		spy.mockRestore();
	});

	it('calls /api/v1/admin/users CRUD endpoints', async () => {
		const mockUser: AdminUserView = {
			id: 'acc_guest1',
			username: 'guest_viewer',
			role: 'guest_user',
			status: 'active',
			mfa_enabled: false,
			created_at: 1700000000,
			updated_at: 1700000000,
			profile_count: 1,
			active_sessions: 0
		};

		const getSpy = vi.spyOn(api, 'get').mockResolvedValue([mockUser]);
		const listed = await adminApi.listUsers();
		expect(getSpy).toHaveBeenCalledWith('/api/v1/admin/users');
		expect(listed).toHaveLength(1);
		getSpy.mockRestore();

		const postSpy = vi.spyOn(api, 'post').mockResolvedValue(mockUser);
		await adminApi.createUser({
			username: 'guest_viewer',
			password: 'ValidPassword123!',
			role: 'guest_user'
		});
		expect(postSpy).toHaveBeenCalledWith('/api/v1/admin/users', {
			username: 'guest_viewer',
			password: 'ValidPassword123!',
			role: 'guest_user'
		});
		await adminApi.resetUserPassword('acc_guest1', 'UpdatedPass123!');
		expect(postSpy).toHaveBeenCalledWith('/api/v1/admin/users/acc_guest1/reset-password', {
			new_password: 'UpdatedPass123!'
		});
		postSpy.mockRestore();

		const putSpy = vi.spyOn(api, 'put').mockResolvedValue({
			...mockUser,
			role: 'standard_user',
			status: 'suspended'
		});
		const updated = await adminApi.updateUser('acc_guest1', {
			role: 'standard_user',
			status: 'suspended'
		});
		expect(putSpy).toHaveBeenCalledWith('/api/v1/admin/users/acc_guest1', {
			role: 'standard_user',
			status: 'suspended'
		});
		expect(updated.status).toBe('suspended');
		putSpy.mockRestore();

		const delSpy = vi
			.spyOn(api, 'delete')
			.mockResolvedValue({ account_id: 'acc_guest1', deleted: true } as DeleteAdminUserResponse);
		const delRes = await adminApi.deleteUser('acc_guest1');
		expect(delSpy).toHaveBeenCalledWith('/api/v1/admin/users/acc_guest1');
		expect(delRes.deleted).toBe(true);
		delSpy.mockRestore();
	});
});
