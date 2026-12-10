/**
 * Reactive Svelte 5 store for Administration Console, Transcode Supervisor & Audit Inspector.
 */

import { adminApi } from '../api/admin';
import { auth } from './auth.svelte';
import { toast } from './toast.svelte';
import type {
	AdminDashboardResponse,
	LiveTranscodeJobView,
	TranscodeLimitsView,
	AuditRecord,
	AuditChainVerificationResult,
	SystemMetricsSnapshot,
	AdminUserView,
	CreateAdminUserRequest,
	UpdateAdminUserRequest
} from '../types/admin';

export class AdminStore {
	dashboard = $state<AdminDashboardResponse | null>(null);
	transcodeJobs = $state<LiveTranscodeJobView[]>([]);
	transcodeLimits = $state<TranscodeLimitsView | null>(null);
	auditLogs = $state<AuditRecord[]>([]);
	verificationResult = $state<AuditChainVerificationResult | null>(null);
	metrics = $state<SystemMetricsSnapshot | null>(null);
	isLoading = $state<boolean>(false);
	isKillingJob = $state<string | null>(null);
	isVerifyingAudit = $state<boolean>(false);
	isClearingCaches = $state<boolean>(false);
	isRestarting = $state<boolean>(false);
	users = $state<AdminUserView[]>([]);
	isLoadingUsers = $state<boolean>(false);
	isMutatingUser = $state<string | null>(null);
	concurrencySliderValue = $state<number>(2);
	auditSearchQuery = $state<string>('');

	filteredAuditLogs = $derived.by(() => {
		if (!this.auditSearchQuery.trim()) {
			return this.auditLogs;
		}
		const q = this.auditSearchQuery.toLowerCase().trim();
		return this.auditLogs.filter(
			(record) =>
				record.event_type.toLowerCase().includes(q) ||
				record.resource_urn.toLowerCase().includes(q) ||
				record.outcome.toLowerCase().includes(q) ||
				record.record_hash_hex.toLowerCase().includes(q)
		);
	});

	activeTranscodeCount = $derived.by(() => {
		return this.transcodeJobs.filter((j) => j.is_transcoding).length;
	});

	/**
	 * Loads all administrative console data.
	 */
	async loadAll(): Promise<void> {
		this.isLoading = true;
		try {
			const [dash, jobs, limits, logs, usersList] = await Promise.all([
				adminApi.getDashboard().catch(() => null),
				adminApi.listTranscodeJobs().catch(() => []),
				adminApi.getTranscodeLimits().catch(() => null),
				adminApi.getAuditLogs(0, 50).catch(() => []),
				auth.isSuperAdmin ? adminApi.listUsers().catch(() => []) : Promise.resolve([])
			]);

			this.dashboard = dash;
			this.transcodeJobs = jobs;
			this.transcodeLimits = limits;
			if (limits) {
				this.concurrencySliderValue = limits.max_concurrent_transcodes;
			}
			this.auditLogs = logs;
			this.users = usersList;
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Admin Load Error: ' + msg);
		} finally {
			this.isLoading = false;
		}
	}

	async loadTranscodeJobs(): Promise<void> {
		try {
			this.transcodeJobs = await adminApi.listTranscodeJobs();
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to load transcode jobs: ' + msg);
		}
	}

	async killJob(sessionId: string): Promise<void> {
		this.isKillingJob = sessionId;
		try {
			const res = await adminApi.killTranscodeJob(sessionId);
			toast.success(
				'Transcode Terminated',
				`Killed session ${res.session_id.slice(0, 8)}, reclaimed ${(res.scratch_bytes_reclaimed / (1024 * 1024)).toFixed(1)} MB`
			);
			await this.loadTranscodeJobs();
			if (this.dashboard) {
				this.dashboard = await adminApi.getDashboard();
			}
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to kill transcode job: ' + msg);
		} finally {
			this.isKillingJob = null;
		}
	}

	async updateLimits(maxConcurrent: number): Promise<void> {
		try {
			const res = await adminApi.updateTranscodeLimits(maxConcurrent);
			this.transcodeLimits = res;
			this.concurrencySliderValue = res.max_concurrent_transcodes;
			toast.success(
				'Limits Updated',
				`Max concurrent video transcodes set to ${res.max_concurrent_transcodes}`
			);
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to update limits: ' + msg);
		}
	}

	async loadAuditLogs(): Promise<void> {
		try {
			this.auditLogs = await adminApi.getAuditLogs(0, 100);
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to load audit logs: ' + msg);
		}
	}

	async verifyAuditChain(): Promise<void> {
		this.isVerifyingAudit = true;
		try {
			const res = await adminApi.verifyAuditLogs();
			this.verificationResult = res;
			if (res.is_valid) {
				toast.success(
					'Cryptographic Audit Verified',
					`All ${res.total_records_evaluated} BLAKE3 hash-chained records verified mathematically`
				);
			} else {
				toast.danger(
					'Audit Tamper Detected',
					`Verification failed at seq ${res.broken_at_seq}: ${res.error_message}`
				);
			}
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Audit verification error: ' + msg);
		} finally {
			this.isVerifyingAudit = false;
		}
	}

	async exportAuditLogs(): Promise<void> {
		try {
			const pkg = await adminApi.exportAuditLogs();
			const jsonStr = JSON.stringify(pkg, null, 2);
			const blob = new Blob([jsonStr], { type: 'application/json' });
			const url = URL.createObjectURL(blob);
			const a = document.createElement('a');
			a.href = url;
			a.download = `umh_audit_export_${pkg.host_id}_${Date.now()}.json`;
			document.body.appendChild(a);
			a.click();
			document.body.removeChild(a);
			URL.revokeObjectURL(url);
			toast.success('Audit Log Exported', `Downloaded ${pkg.total_records} signed records`);
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Export failed: ' + msg);
		}
	}

	async clearCaches(): Promise<void> {
		this.isClearingCaches = true;
		try {
			const res = await adminApi.clearCaches();
			const mbReclaimed = (res.cleared_scratch_bytes / (1024 * 1024)).toFixed(1);
			toast.success(
				'Caches Purged',
				`Pruned ${res.pruned_streaming_sessions} sessions, cleared ${mbReclaimed} MB scratch storage`
			);
			await this.loadAll();
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Clear caches failed: ' + msg);
		} finally {
			this.isClearingCaches = false;
		}
	}

	async scheduleRestart(): Promise<void> {
		this.isRestarting = true;
		try {
			const res = await adminApi.scheduleRestart(5);
			toast.warning('Host Restarting', res.message || 'Host restart scheduled in 5 seconds');
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Restart failed: ' + msg);
		} finally {
			this.isRestarting = false;
		}
	}

	async loadUsers(): Promise<void> {
		if (!auth.isSuperAdmin) {
			this.users = [];
			return;
		}
		this.isLoadingUsers = true;
		try {
			this.users = await adminApi.listUsers();
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to load users: ' + msg);
		} finally {
			this.isLoadingUsers = false;
		}
	}

	async createUser(payload: CreateAdminUserRequest): Promise<boolean> {
		this.isMutatingUser = '__create__';
		try {
			const created = await adminApi.createUser(payload);
			this.users = [...this.users, created];
			toast.success('Account Created', `Created ${created.username} (${created.role})`);
			await this.loadAuditLogs();
			if (this.dashboard) {
				this.dashboard = await adminApi.getDashboard().catch(() => this.dashboard);
			}
			return true;
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to create account: ' + msg);
			return false;
		} finally {
			this.isMutatingUser = null;
		}
	}

	async updateUser(accountId: string, payload: UpdateAdminUserRequest): Promise<boolean> {
		this.isMutatingUser = accountId;
		try {
			const updated = await adminApi.updateUser(accountId, payload);
			this.users = this.users.map((u) => (u.id === accountId ? updated : u));
			toast.success('Account Updated', `${updated.username}: ${updated.role} (${updated.status})`);
			await this.loadAuditLogs();
			return true;
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to update account: ' + msg);
			return false;
		} finally {
			this.isMutatingUser = null;
		}
	}

	async resetUserPassword(accountId: string, newPassword: string): Promise<boolean> {
		this.isMutatingUser = accountId;
		try {
			const updated = await adminApi.resetUserPassword(accountId, newPassword);
			this.users = this.users.map((u) => (u.id === accountId ? updated : u));
			toast.success('Password Reset', `Password updated for ${updated.username} and existing sessions revoked`);
			await this.loadAuditLogs();
			return true;
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to reset password: ' + msg);
			return false;
		} finally {
			this.isMutatingUser = null;
		}
	}

	async deleteUser(accountId: string): Promise<boolean> {
		this.isMutatingUser = accountId;
		try {
			await adminApi.deleteUser(accountId);
			this.users = this.users.filter((u) => u.id !== accountId);
			toast.success('Account Deleted', 'Account removed and active sessions terminated');
			await this.loadAuditLogs();
			if (this.dashboard) {
				this.dashboard = await adminApi.getDashboard().catch(() => this.dashboard);
			}
			return true;
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to delete account: ' + msg);
			return false;
		} finally {
			this.isMutatingUser = null;
		}
	}
}

export const adminStore = new AdminStore();
