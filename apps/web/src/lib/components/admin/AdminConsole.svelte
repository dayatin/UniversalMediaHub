<script lang="ts">
	import { onMount } from 'svelte';
	import { adminStore } from '../../stores/admin.svelte';
	import { auth } from '../../stores/auth.svelte';
	import { sharesApi } from '$lib/api/shares';
	import { toast } from '$lib/stores/toast.svelte';
	import type { AdminUserRole, AdminUserView } from '../../types/admin';
	import Button from '../Button.svelte';
	import Badge from '../Badge.svelte';
	import Card from '../Card.svelte';
	import { focusTrap } from '$lib/actions/focusTrap';
	import { formatBytes } from '../../stores/storage.svelte';

	interface Props {
		onOpenLogin?: () => void;
		onOpenBootstrap?: () => void;
	}

	let { onOpenLogin, onOpenBootstrap }: Props = $props();

	type AdminTab = 'overview' | 'users' | 'audit';
	let activeTab = $state<AdminTab>('overview');

	let isRestartConfirmOpen = $state<boolean>(false);
	let isClearCacheConfirmOpen = $state<boolean>(false);

	// Users & Roles modal state
	let isCreateUserOpen = $state<boolean>(false);
	let newUsername = $state<string>('');
	let newPassword = $state<string>('');
	let newRole = $state<AdminUserRole>('standard_user');
	let newProfileName = $state<string>('');

	let resetPasswordTarget = $state<AdminUserView | null>(null);
	let resetPasswordValue = $state<string>('');

	let deleteUserTarget = $state<AdminUserView | null>(null);
	let publicSharesEnabled = $state<boolean>(true);
	let isTogglingShares = $state<boolean>(false);

	$effect(() => {
		if (auth.isAdmin) {
			void sharesApi
				.getAdminShareSettings()
				.then((s) => {
					publicSharesEnabled = s.public_shares_enabled;
				})
				.catch(() => {});
		}
	});

	async function toggleGlobalShares() {
		isTogglingShares = true;
		try {
			const next = !publicSharesEnabled;
			const res = await sharesApi.updateAdminShareSettings(next);
			publicSharesEnabled = res.public_shares_enabled;
			toast.info(
				'Share Policy Updated',
				res.public_shares_enabled ? 'Public share links enabled globally' : 'Public share links disabled globally'
			);
		} catch (err: any) {
			toast.danger('Policy Update Failed', err?.message || 'Unable to update public share setting');
		} finally {
			isTogglingShares = false;
		}
	}

	let activeSuperAdminCount = $derived(
		adminStore.users.filter((u) => u.role === 'super_admin' && u.status === 'active').length
	);

	function isLastActiveSuperAdmin(user: AdminUserView): boolean {
		return user.role === 'super_admin' && user.status === 'active' && activeSuperAdminCount <= 1;
	}

	function roleLabel(role: AdminUserRole): string {
		switch (role) {
			case 'super_admin':
				return 'SuperAdmin';
			case 'host_admin':
				return 'HostAdmin';
			case 'standard_user':
				return 'StandardUser';
			case 'guest_user':
				return 'GuestUser';
		}
	}

	async function submitCreateUser(e: Event) {
		e.preventDefault();
		if (!newUsername.trim() || !newPassword) return;
		const ok = await adminStore.createUser({
			username: newUsername.trim(),
			password: newPassword,
			role: newRole,
			profile_name: newProfileName.trim() || undefined
		});
		if (ok) {
			newUsername = '';
			newPassword = '';
			newRole = 'standard_user';
			newProfileName = '';
			isCreateUserOpen = false;
		}
	}

	async function submitResetPassword(e: Event) {
		e.preventDefault();
		if (!resetPasswordTarget || !resetPasswordValue) return;
		const ok = await adminStore.resetUserPassword(resetPasswordTarget.id, resetPasswordValue);
		if (ok) {
			resetPasswordTarget = null;
			resetPasswordValue = '';
		}
	}

	onMount(() => {
		if (auth.isAdmin) {
			void adminStore.loadAll();
		}
	});

	function formatUptime(secs: number): string {
		const days = Math.floor(secs / 86400);
		const hours = Math.floor((secs % 86400) / 3600);
		const minutes = Math.floor((secs % 3600) / 60);
		if (days > 0) return `${days}d ${hours}h ${minutes}m`;
		if (hours > 0) return `${hours}h ${minutes}m`;
		return `${minutes}m`;
	}

	function getOutcomeBadgeVariant(outcome: string): 'success' | 'danger' | 'warning' | 'neutral' {
		switch (outcome.toLowerCase()) {
			case 'success':
				return 'success';
			case 'denied':
			case 'failed':
				return 'danger';
			default:
				return 'neutral';
		}
	}
</script>

<div class="space-y-8 animate-fade-in pb-12">
	<!-- Admin Header -->
	<div class="flex flex-col md:flex-row md:items-center justify-between gap-4 bg-surface/90 border border-edge rounded-2xl p-6 backdrop-blur-md">
		<div class="space-y-1">
			<div class="flex items-center space-x-2.5">
				<div class="w-8 h-8 rounded-lg bg-accent/10 border border-accent/25 flex items-center justify-center text-accent">
					<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M9 12l2 2 4-4m5.618-4.016A11.955 11.955 0 0112 2.944a11.955 11.955 0 01-8.618 3.04A12.02 12.02 0 003 9c0 5.591 3.824 10.29 9 11.622 5.176-1.332 9-6.03 9-11.622 0-1.042-.133-2.052-.382-3.016z" />
					</svg>
				</div>
				<h1 class="text-2xl font-extrabold text-ink tracking-tight">System Administration Console</h1>
				<Badge variant="info">Host Control</Badge>
			</div>
			<p class="text-xs text-ink-muted">
				Live transcode supervisor, dynamic concurrency limits, and cryptographic BLAKE3 tamper-evident audit logging.
			</p>
		</div>

	<!-- Global Maintenance Actions -->
		<div class="flex items-center space-x-2.5">
			{#if auth.isAdmin}
				<Button variant="secondary" size="sm" onclick={() => (isClearCacheConfirmOpen = true)}>
				<svg class="w-3.5 h-3.5 mr-1.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M19 7l-.867 12.142A2 2 0 0116.138 21H7.862a2 2 0 01-1.995-1.858L5 7m5 4v6m4-6v6m1-10V4a1 1 0 00-1-1h-4a1 1 0 00-1 1v3M4 7h16" />
				</svg>
				Clear Caches
			</Button>

			{#if auth.isSuperAdmin}
				<Button variant="danger" size="sm" onclick={() => (isRestartConfirmOpen = true)}>
					<svg class="w-3.5 h-3.5 mr-1.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 4v5h.582m15.356 2A8.001 8.001 0 004.582 9m0 0H9m11 11v-5h-.581m0 0a8.003 8.003 0 01-15.357-2m15.357 2H15" />
					</svg>
					Restart Host
				</Button>
			{/if}

			<Button
				variant="ghost"
				size="sm"
				onclick={() => void adminStore.loadAll()}
				loading={adminStore.isLoading}
				title="Refresh admin telemetry"
				ariaLabel="Refresh admin telemetry"
			>
				<svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 4v5h.582m15.356 2A8.001 8.001 0 004.582 9m0 0H9m11 11v-5h-.581m0 0a8.003 8.003 0 01-15.357-2m15.357 2H15" />
				</svg>
			</Button>
			{/if}
		</div>
	</div>

	{#if auth.isAdmin}
		<!-- Admin Console Sub-Tabs -->
		<div class="flex flex-wrap items-center gap-2 border-b border-edge pb-3" role="tablist" aria-label="Admin Console Sections">
			<button
				type="button"
				role="tab"
				aria-selected={activeTab === 'overview'}
				onclick={() => (activeTab = 'overview')}
				class="px-3.5 py-1.5 rounded-xl text-xs font-semibold transition-colors {activeTab === 'overview'
					? 'bg-accent text-accent-ink shadow-sm'
					: 'bg-surface border border-edge text-ink-secondary hover:text-ink'}"
			>
				Overview & Transcodes
			</button>
			<button
				type="button"
				role="tab"
				aria-selected={activeTab === 'users'}
				onclick={() => {
					activeTab = 'users';
					if (auth.isSuperAdmin && adminStore.users.length === 0) {
						void adminStore.loadUsers();
					}
				}}
				class="px-3.5 py-1.5 rounded-xl text-xs font-semibold transition-colors flex items-center gap-1.5 {activeTab === 'users'
					? 'bg-accent text-accent-ink shadow-sm'
					: 'bg-surface border border-edge text-ink-secondary hover:text-ink'}"
			>
				<span>Users & Roles</span>
				{#if auth.isSuperAdmin && adminStore.users.length > 0}
					<span class="px-1.5 py-0.2 rounded-full text-[10px] {activeTab === 'users' ? 'bg-black/20 text-accent-ink' : 'bg-surface-inset text-ink-muted'}">
						{adminStore.users.length}
					</span>
				{/if}
			</button>
			<button
				type="button"
				role="tab"
				aria-selected={activeTab === 'audit'}
				onclick={() => (activeTab = 'audit')}
				class="px-3.5 py-1.5 rounded-xl text-xs font-semibold transition-colors {activeTab === 'audit'
					? 'bg-accent text-accent-ink shadow-sm'
					: 'bg-surface border border-edge text-ink-secondary hover:text-ink'}"
			>
				BLAKE3 Audit Logs
			</button>
		</div>
	{/if}

	{#if !auth.isAdmin}
		<Card class="p-8 flex flex-col items-center text-center gap-4 border-amber-500/35 bg-amber-500/10">
			<div class="w-14 h-14 rounded-2xl bg-amber-500/15 border border-amber-500/35 flex items-center justify-center text-status-warning">
				<svg class="w-7 h-7" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 15v2m-6 4h12a2 2 0 002-2v-6a2 2 0 00-2-2H6a2 2 0 00-2 2v6a2 2 0 002 2zm10-10V7a4 4 0 00-8 0v4h8z" />
				</svg>
			</div>
			<div class="space-y-1 max-w-md">
				<h2 class="text-lg font-bold text-ink">Administrator Authorization Required</h2>
				<p class="text-xs text-ink-muted leading-relaxed">
					Sign in with a HostAdmin or SuperAdmin account to view live system telemetry, manage transcode workers, and verify cryptographic BLAKE3 audit chains.
				</p>
			</div>
			<div class="flex flex-wrap items-center justify-center gap-3">
				{#if onOpenLogin}
					<Button variant="primary" onclick={onOpenLogin}>
						Sign In as Administrator
					</Button>
				{/if}
				{#if auth.bootstrapPending && onOpenBootstrap}
					<Button variant="outline" onclick={onOpenBootstrap}>
						Complete First-Time Setup
					</Button>
				{/if}
			</div>
		</Card>
	{/if}

	<!-- System Telemetry Overview Cards -->
	{#if activeTab === 'overview' && adminStore.dashboard}
		{@const d = adminStore.dashboard}
		<div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
			<!-- Host System Card -->
			<div class="bg-surface border border-edge rounded-xl p-4 space-y-3">
				<div class="flex items-center justify-between">
					<span class="text-xs font-semibold text-ink-muted uppercase tracking-wider">Host Node</span>
					<Badge variant="success">Online</Badge>
				</div>
				<div>
					<div class="text-lg font-bold text-ink">{d.system.node_role}</div>
					<div class="text-xs text-ink-muted mt-0.5">v{d.system.version} • Uptime {formatUptime(d.system.uptime_secs)}</div>
				</div>
				<!-- CPU Utilization Gauge -->
				<div class="space-y-1 pt-1 border-t border-edge">
					<div class="flex justify-between text-xs text-ink-muted">
						<span>CPU Utilization</span>
						<span class="font-mono text-ink">{d.system.cpu_usage_pct.toFixed(1)}%</span>
					</div>
					<div class="w-full h-1.5 bg-surface-elevated rounded-full overflow-hidden">
						<div
							class="h-full bg-accent transition-all duration-300"
							style="width: {Math.min(d.system.cpu_usage_pct, 100)}%"
						></div>
					</div>
				</div>
				<!-- Memory RSS Gauge -->
				<div class="space-y-1">
					<div class="flex justify-between text-xs text-ink-muted">
						<span>Memory RSS</span>
						<span class="font-mono text-ink">{d.system.memory_used_mb} / {d.system.memory_total_mb} MB</span>
					</div>
					<div class="w-full h-1.5 bg-surface-elevated rounded-full overflow-hidden">
						<div
							class="h-full bg-indigo-500 transition-all duration-300"
							style="width: {Math.min((d.system.memory_used_mb / (d.system.memory_total_mb || 1)) * 100, 100)}%"
						></div>
					</div>
				</div>
			</div>

			<!-- Streaming Sessions Card -->
			<div class="bg-surface border border-edge rounded-xl p-4 space-y-3">
				<div class="flex items-center justify-between">
					<span class="text-xs font-semibold text-ink-muted uppercase tracking-wider">Active Playback</span>
					<span class="text-xs font-mono text-accent font-bold">{d.streaming.total_active_sessions} Sessions</span>
				</div>
				<div class="grid grid-cols-3 gap-2 text-center pt-2">
					<div class="p-2 rounded bg-surface-inset border border-edge">
						<div class="text-[10px] text-ink-muted uppercase">Transcode</div>
						<div class="text-base font-bold text-status-danger mt-0.5">{d.streaming.transcoding_sessions}</div>
					</div>
					<div class="p-2 rounded bg-surface-inset border border-edge">
						<div class="text-[10px] text-ink-muted uppercase">Remux</div>
						<div class="text-base font-bold text-status-warning mt-0.5">{d.streaming.direct_stream_sessions}</div>
					</div>
					<div class="p-2 rounded bg-surface-inset border border-edge">
						<div class="text-[10px] text-ink-muted uppercase">Direct</div>
						<div class="text-base font-bold text-status-success mt-0.5">{d.streaming.direct_play_sessions}</div>
					</div>
				</div>
				<div class="text-xs text-ink-muted pt-2 border-t border-edge flex justify-between">
					<span>Concurrency Cap:</span>
					<span class="font-bold text-ink font-mono">{d.streaming.max_concurrent_transcodes} slots</span>
				</div>
			</div>

			<!-- Storage Studio Card -->
			<div class="bg-surface border border-edge rounded-xl p-4 space-y-3">
				<div class="flex items-center justify-between">
					<span class="text-xs font-semibold text-ink-muted uppercase tracking-wider">Storage studio</span>
					<span class="text-xs font-mono text-status-success font-bold">{d.storage.active_roots} / {d.storage.total_roots} Active</span>
				</div>
				<div>
					<div class="text-lg font-bold text-ink">{formatBytes(d.storage.total_used_bytes)} Used</div>
					<div class="text-xs text-ink-muted mt-0.5">{formatBytes(d.storage.total_available_bytes)} Available</div>
				</div>
				<div class="text-xs text-ink-muted pt-2 border-t border-edge flex justify-between">
					<span>Degraded/Offline:</span>
					<span class="font-bold {d.storage.degraded_or_offline_roots > 0 ? 'text-status-danger' : 'text-ink-muted'} font-mono">
						{d.storage.degraded_or_offline_roots} roots
					</span>
				</div>
			</div>

			<!-- Identity & Security Card -->
			<div class="bg-surface border border-edge rounded-xl p-4 space-y-3">
				<div class="flex items-center justify-between">
					<span class="text-xs font-semibold text-ink-muted uppercase tracking-wider">Security & Devices</span>
					<Badge variant="neutral">{d.active_ws_connections} WebSockets</Badge>
				</div>
				<div class="grid grid-cols-2 gap-2 text-center pt-2">
					<div class="p-2 rounded bg-surface-inset border border-edge">
						<div class="text-[10px] text-ink-muted uppercase">Accounts</div>
						<div class="text-base font-bold text-ink mt-0.5">{d.users.total_accounts}</div>
					</div>
					<div class="p-2 rounded bg-surface-inset border border-edge">
						<div class="text-[10px] text-ink-muted uppercase">Paired Devices</div>
						<div class="text-base font-bold text-accent mt-0.5">{d.users.total_enrolled_devices}</div>
					</div>
				</div>
				<div class="text-xs text-ink-muted pt-2 border-t border-edge flex justify-between">
					<span>Active Tokens:</span>
					<span class="font-bold text-ink font-mono">{d.users.active_session_tokens}</span>
				</div>
				<div class="text-xs text-ink-muted pt-2 border-t border-edge flex items-center justify-between gap-2">
					<span>Public Shares:</span>
					<Button
						variant={publicSharesEnabled ? 'secondary' : 'danger'}
						size="sm"
						loading={isTogglingShares}
						onclick={() => void toggleGlobalShares()}
					>
						{publicSharesEnabled ? 'Enabled' : 'Disabled'}
					</Button>
				</div>
			</div>
		</div>
	{/if}

	<!-- Live Transcode Supervisor Section (FR-STM-004, NFR-RES-001) -->
	{#if activeTab === 'overview'}
	<section class="space-y-4">
		<div class="flex flex-col md:flex-row md:items-center justify-between gap-3 border-b border-edge pb-3">
			<div>
				<h2 class="text-lg font-bold text-ink flex items-center space-x-2">
					<svg class="w-5 h-5 text-status-danger" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M15 10l4.553-2.276A1 1 0 0121 8.618v6.764a1 1 0 01-1.447.894L15 14M5 18h8a2 2 0 002-2V8a2 2 0 00-2-2H5a2 2 0 00-2 2v8a2 2 0 002 2z" />
					</svg>
					<span>Live Transcode Supervisor</span>
				</h2>
				<p class="text-xs text-ink-muted">
					Real-time streaming process inspector, scratch disk quota enforcement, and emergency kill switches.
				</p>
			</div>

			<!-- Dynamic Concurrency Slider -->
			<div class="flex items-center space-x-3 bg-surface-inset border border-edge p-2.5 rounded-xl">
				<span class="text-xs font-medium text-ink-secondary">Concurrency Limit:</span>
				<input
					type="range"
					min="1"
					max="8"
					step="1"
					bind:value={adminStore.concurrencySliderValue}
					class="w-24 h-1.5 bg-surface-elevated rounded appearance-none accent-blue-500 cursor-pointer"
					aria-label="Max concurrent transcodes slider"
				/>
				<span class="text-xs font-mono font-bold text-accent w-4">{adminStore.concurrencySliderValue}</span>
				<Button
					variant="secondary"
					size="sm"
					disabled={!auth.isSuperAdmin}
					onclick={() => void adminStore.updateLimits(adminStore.concurrencySliderValue)}
				>
					{auth.isSuperAdmin ? 'Save' : 'SuperAdmin Only'}
				</Button>
				<!-- 4K CPU Prohibition Guardrail Pill -->
				<span class="px-2 py-0.5 rounded text-[10px] font-bold bg-red-500/10 text-red-700 dark:text-red-300 border border-red-500/25" title="4K CPU transcoding strictly prohibited to safeguard host stability">
					4K CPU Blocked
				</span>
			</div>
		</div>

		<!-- Active Transcode Jobs Table -->
		{#if adminStore.transcodeJobs.length > 0}
			<div class="bg-surface border border-edge rounded-xl overflow-hidden shadow-xl">
				<div class="overflow-x-auto">
					<table class="w-full text-left text-xs">
						<thead class="bg-surface-inset text-ink-muted font-semibold uppercase tracking-wider border-b border-edge">
							<tr>
								<th class="hidden md:table-cell py-3 px-4">Session ID</th>
								<th class="py-3 px-3 sm:px-4">Media</th>
								<th class="py-3 px-3 sm:px-4">Decision</th>
								<th class="hidden sm:table-cell py-3 px-4">Client</th>
								<th class="hidden sm:table-cell py-3 px-4">Position</th>
								<th class="hidden lg:table-cell py-3 px-4">Scratch Used</th>
								<th class="py-3 px-3 sm:px-4 text-center">Action</th>
							</tr>
						</thead>
						<tbody class="divide-y divide-edge">
							{#each adminStore.transcodeJobs as job}
								<tr class="hover:bg-surface-elevated transition-colors">
									<td class="hidden md:table-cell py-3 px-4 font-mono text-ink-secondary">{job.session_id.slice(0, 10)}...</td>
									<td class="py-3 px-3 sm:px-4">
										<div class="font-medium text-ink truncate max-w-[140px] sm:max-w-none">{job.media_id}</div>
										<div class="text-[10px] text-ink-muted">{job.version_id} • {Math.round(job.bitrate_kbps / 1000)} Mbps</div>
									</td>
									<td class="py-3 px-3 sm:px-4">
										<span class="px-2 py-0.5 rounded text-[10px] font-bold {job.decision === 'FullTranscode' ? 'bg-red-500/15 text-red-700 dark:text-red-300 border border-red-500/30' : job.decision === 'Remux' ? 'bg-amber-500/15 text-amber-800 dark:text-amber-300 border border-amber-500/30' : 'bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 border border-emerald-500/30'}">
											{job.decision}
										</span>
									</td>
									<td class="hidden sm:table-cell py-3 px-4 text-ink-muted">
										<div>{job.client_platform}</div>
										<div class="text-[10px] text-ink-muted font-mono">{job.device_id.slice(0, 8)}</div>
									</td>
									<td class="hidden sm:table-cell py-3 px-4 font-mono text-ink-secondary">
										{Math.round(job.current_position_secs)}s / {job.duration_secs}s
									</td>
									<td class="hidden lg:table-cell py-3 px-4 font-mono text-ink-muted">
										{formatBytes(job.scratch_bytes_used)}
									</td>
									<td class="py-3 px-3 sm:px-4 text-center">
										<Button
											variant="danger"
											size="sm"
											loading={adminStore.isKillingJob === job.session_id}
											onclick={() => void adminStore.killJob(job.session_id)}
										>
											Kill
										</Button>
									</td>
								</tr>
							{/each}
						</tbody>
					</table>
				</div>
			</div>
		{:else}
			<div class="text-center py-10 bg-surface/60 rounded-xl border border-edge p-6">
				<svg class="w-10 h-10 text-ink-muted mx-auto mb-2" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M15 10l4.553-2.276A1 1 0 0121 8.618v6.764a1 1 0 01-1.447.894L15 14M5 18h8a2 2 0 002-2V8a2 2 0 00-2-2H5a2 2 0 00-2 2v8a2 2 0 002 2z" />
				</svg>
				<h3 class="text-sm font-semibold text-ink">No active playback or transcode sessions</h3>
				<p class="text-xs text-ink-muted max-w-sm mx-auto mt-1">
					Streaming sessions started by web, mobile, desktop, or TV clients will appear here with live resource metrics.
				</p>
			</div>
		{/if}
	</section>
	{/if}

	<!-- Users & Roles Management Tab (RequireSuperAdmin, Subphase 1.2.1) -->
	{#if activeTab === 'users'}
		<section class="space-y-5">
			<div class="flex flex-col md:flex-row md:items-center justify-between gap-3 border-b border-edge pb-3">
				<div>
					<h2 class="text-lg font-bold text-ink">Users & RBAC Roles</h2>
					<p class="text-xs text-ink-muted">
						Manage household, host administrator, and guest accounts across the Hub (`RequireSuperAdmin`).
					</p>
				</div>
				{#if auth.isSuperAdmin}
					<div class="flex items-center gap-2">
						<Button variant="ghost" size="sm" onclick={() => void adminStore.loadUsers()} loading={adminStore.isLoadingUsers}>
							Refresh
						</Button>
						<Button variant="primary" size="sm" onclick={() => (isCreateUserOpen = true)}>
							+ Create User
						</Button>
					</div>
				{/if}
			</div>

			{#if !auth.isSuperAdmin}
				<Card class="p-6 border-amber-500/35 bg-amber-500/10 text-center space-y-2">
					<h3 class="text-sm font-bold text-ink">SuperAdmin Privileges Required</h3>
					<p class="text-xs text-ink-muted max-w-lg mx-auto">
						Your current role ({auth.account?.role ?? 'unknown'}) can manage local node operations, transcodes, and storage roots, but user and role provisioning is restricted to `SuperAdmin`.
					</p>
				</Card>
			{:else}
				<div class="bg-surface border border-edge rounded-xl overflow-hidden shadow-xl">
					<div class="overflow-x-auto">
						<table class="w-full text-left text-xs">
							<thead class="bg-surface-inset text-ink-muted font-semibold uppercase tracking-wider border-b border-edge">
								<tr>
									<th class="py-3 px-4">Username</th>
									<th class="py-3 px-4">Role</th>
									<th class="py-3 px-4">Status</th>
									<th class="hidden md:table-cell py-3 px-4">Profiles / Sessions</th>
									<th class="py-3 px-4 text-right">Actions</th>
								</tr>
							</thead>
							<tbody class="divide-y divide-edge">
								{#each adminStore.users as user (user.id)}
									{@const lockedSuper = isLastActiveSuperAdmin(user)}
									{@const isSelf = auth.account?.id === user.id}
									<tr class="hover:bg-surface-elevated transition-colors">
										<td class="py-3 px-4">
											<div class="font-semibold text-ink flex items-center gap-2">
												<span>{user.username}</span>
												{#if isSelf}
													<Badge variant="info">You</Badge>
												{/if}
											</div>
											<div class="text-[10px] font-mono text-ink-muted">{user.id}</div>
										</td>
										<td class="py-3 px-4">
											<select
												aria-label={`Role for ${user.username}`}
												value={user.role}
												disabled={lockedSuper || adminStore.isMutatingUser === user.id}
												onchange={(e) => {
													const val = (e.currentTarget as HTMLSelectElement).value as AdminUserRole;
													void adminStore.updateUser(user.id, { role: val });
												}}
												class="px-2.5 py-1 rounded-lg bg-surface-elevated border border-edge text-xs text-ink focus:outline-none focus:border-accent disabled:opacity-60"
											>
												<option value="super_admin">SuperAdmin</option>
												<option value="host_admin">HostAdmin</option>
												<option value="standard_user">StandardUser</option>
												<option value="guest_user">GuestUser</option>
											</select>
										</td>
										<td class="py-3 px-4">
											<Badge variant={user.status === 'active' ? 'success' : 'danger'}>
												{user.status === 'active' ? 'Active' : 'Suspended'}
											</Badge>
										</td>
										<td class="hidden md:table-cell py-3 px-4 font-mono text-ink-muted">
											{user.profile_count} profiles • {user.active_sessions} sessions
										</td>
										<td class="py-3 px-4">
											<div class="flex items-center justify-end gap-2">
												<Button
													variant="secondary"
													size="sm"
													disabled={lockedSuper || adminStore.isMutatingUser === user.id}
													onclick={() =>
														void adminStore.updateUser(user.id, {
															status: user.status === 'active' ? 'suspended' : 'active'
														})
													}
												>
													{user.status === 'active' ? 'Suspend' : 'Activate'}
												</Button>
												<Button
													variant="outline"
													size="sm"
													disabled={adminStore.isMutatingUser === user.id}
													onclick={() => {
														resetPasswordTarget = user;
														resetPasswordValue = '';
													}}
												>
													Reset PW
												</Button>
												<Button
													variant="danger"
													size="sm"
													disabled={isSelf || lockedSuper || adminStore.isMutatingUser === user.id}
													onclick={() => (deleteUserTarget = user)}
												>
													Delete
												</Button>
											</div>
										</td>
									</tr>
								{/each}
							</tbody>
						</table>
					</div>
				</div>
			{/if}
		</section>
	{/if}

	<!-- Cryptographic BLAKE3 Audit Log Inspector (FR-IAM-010, ADR-012) -->
	{#if activeTab === 'audit'}
	<section class="space-y-4">
		<div class="flex flex-col md:flex-row md:items-center justify-between gap-3 border-b border-edge pb-3">
			<div>
				<h2 class="text-lg font-bold text-ink flex items-center space-x-2">
					<svg class="w-5 h-5 text-accent" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M9 12h6m-6 4h6m2 5H7a2 2 0 01-2-2V5a2 2 0 012-2h5.586a1 1 0 01.707.293l5.414 5.414a1 1 0 01.293.707V19a2 2 0 01-2 2z" />
					</svg>
					<span>Cryptographic BLAKE3 Audit Log Inspector</span>
				</h2>
				<p class="text-xs text-ink-muted">
					Tamper-evident canonical CBOR append-only hash chain: H(n) = BLAKE3(H(n-1) || CBOR(n)).
				</p>
			</div>

			<!-- Search, Verify Chain, Export Actions -->
			<div class="flex items-center space-x-2.5">
				<div class="relative w-48">
					<input
						type="text"
						bind:value={adminStore.auditSearchQuery}
						placeholder="Search audit trail..."
						class="w-full pl-8 pr-3 py-1.5 bg-surface-elevated border border-edge rounded-xl text-xs text-ink placeholder-ink-muted focus:outline-none focus:border-accent"
					/>
					<svg class="w-3.5 h-3.5 text-ink-muted absolute left-2.5 top-2.5 pointer-events-none" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z" />
					</svg>
				</div>

				<Button
					variant="secondary"
					size="sm"
					loading={adminStore.isVerifyingAudit}
					onclick={() => void adminStore.verifyAuditChain()}
				>
					<svg class="w-3.5 h-3.5 mr-1.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M9 12l2 2 4-4m5.618-4.016A11.955 11.955 0 0112 2.944a11.955 11.955 0 01-8.618 3.04A12.02 12.02 0 003 9c0 5.591 3.824 10.29 9 11.622 5.176-1.332 9-6.03 9-11.622 0-1.042-.133-2.052-.382-3.016z" />
					</svg>
					Verify Chain
				</Button>

				{#if auth.isSuperAdmin}
					<Button
						variant="outline"
						size="sm"
						onclick={() => void adminStore.exportAuditLogs()}
					>
						<svg class="w-3.5 h-3.5 mr-1.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 16v1a3 3 0 003 3h10a3 3 0 003-3v-1m-4-4l-4 4m0 0l-4-4m4 4V4" />
						</svg>
						Signed Export
					</Button>
				{/if}
			</div>
		</div>

		<!-- Verification Result Banner -->
		{#if adminStore.verificationResult}
			{@const res = adminStore.verificationResult}
			<div class="p-3 rounded-xl border {res.is_valid ? 'bg-emerald-500/10 border-emerald-500/35 text-emerald-700 dark:text-emerald-300' : 'bg-red-500/10 border-red-500/35 text-red-700 dark:text-red-300'} flex items-center justify-between text-xs">
				<div class="flex items-center space-x-2">
					{#if res.is_valid}
						<svg class="w-4 h-4 text-status-success" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M5 13l4 4L19 7" />
						</svg>
						<span><strong>Chain Intact:</strong> Evaluated {res.total_records_evaluated} records with zero hash collisions or tampering.</span>
					{:else}
						<svg class="w-4 h-4 text-status-danger" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 9v2m0 4h.01m-6.938 4h13.856c1.54 0 2.502-1.667 1.732-3L13.732 4c-.77-1.333-2.694-1.333-3.464 0L3.34 16c-.77 1.333.192 3 1.732 3z" />
						</svg>
						<span><strong>Tamper Detected:</strong> Verification failed at sequence #{res.broken_at_seq}: {res.error_message}</span>
					{/if}
				</div>
				<button type="button" class="text-ink-muted hover:text-ink" onclick={() => { adminStore.verificationResult = null; }}>Dismiss</button>
			</div>
		{/if}

		<!-- Audit Logs Table -->
		<div class="bg-surface border border-edge rounded-xl overflow-hidden shadow-xl">
			<div class="overflow-x-auto max-h-[460px]">
				<table class="w-full text-left text-xs">
					<thead class="sticky top-0 bg-surface-inset text-ink-muted font-semibold uppercase tracking-wider border-b border-edge z-10">
						<tr>
							<th class="hidden sm:table-cell py-3 px-4 w-14 text-center">#Seq</th>
							<th class="py-3 px-3 sm:px-4">Event Type</th>
							<th class="hidden md:table-cell py-3 px-4">Resource URN</th>
							<th class="py-3 px-3 sm:px-4">Outcome</th>
							<th class="hidden lg:table-cell py-3 px-4">BLAKE3 Record Hash</th>
							<th class="py-3 px-3 sm:px-4 text-right">Timestamp</th>
						</tr>
					</thead>
					<tbody class="divide-y divide-edge">
						{#each adminStore.filteredAuditLogs as record}
							<tr class="hover:bg-surface-elevated transition-colors">
								<td class="hidden sm:table-cell py-2.5 px-4 text-center font-mono text-ink-muted">#{record.seq}</td>
								<td class="py-2.5 px-3 sm:px-4 font-semibold text-ink">{record.event_type}</td>
								<td class="hidden md:table-cell py-2.5 px-4 font-mono text-ink-muted truncate max-w-xs">{record.resource_urn}</td>
								<td class="py-2.5 px-3 sm:px-4">
									<Badge variant={getOutcomeBadgeVariant(record.outcome)}>
										{record.outcome}
									</Badge>
								</td>
								<td class="hidden lg:table-cell py-2.5 px-4 font-mono text-[11px] text-accent" title={record.record_hash_hex}>
									{record.record_hash_hex.slice(0, 12)}...
								</td>
								<td class="py-2.5 px-3 sm:px-4 text-right text-ink-muted font-mono text-[11px] whitespace-nowrap">
									{new Date(record.timestamp_ms).toLocaleTimeString()}
								</td>
							</tr>
						{/each}
					</tbody>
				</table>
			</div>
		</div>
	</section>
	{/if}
</div>

<!-- Create User Modal -->
{#if isCreateUserOpen}
	<div
		class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 backdrop-blur-sm animate-fade-in"
		role="dialog"
		aria-modal="true"
		aria-label="Create Account"
		use:focusTrap={{ onClose: () => (isCreateUserOpen = false) }}
	>
		<form class="w-full max-w-md bg-surface border border-edge rounded-2xl p-6 shadow-2xl space-y-4" onsubmit={submitCreateUser}>
			<h3 class="text-base font-bold text-ink">Create Account</h3>
			<div class="space-y-3">
				<div>
					<label class="block text-xs font-medium text-ink-secondary mb-1" for="create-user-username">Username</label>
					<input
						id="create-user-username"
						type="text"
						required
						minlength="3"
						bind:value={newUsername}
						placeholder="e.g. guest_livingroom"
						class="w-full px-3 py-2 bg-surface-elevated border border-edge rounded-xl text-xs text-ink focus:outline-none focus:border-accent"
					/>
				</div>
				<div>
					<label class="block text-xs font-medium text-ink-secondary mb-1" for="create-user-password">Password</label>
					<input
						id="create-user-password"
						type="password"
						required
						minlength="8"
						bind:value={newPassword}
						placeholder="Minimum 8 chars (upper, lower, number/symbol)"
						class="w-full px-3 py-2 bg-surface-elevated border border-edge rounded-xl text-xs text-ink focus:outline-none focus:border-accent"
					/>
				</div>
				<div>
					<label class="block text-xs font-medium text-ink-secondary mb-1" for="create-user-role">RBAC Role</label>
					<select
						id="create-user-role"
						bind:value={newRole}
						class="w-full px-3 py-2 bg-surface-elevated border border-edge rounded-xl text-xs text-ink focus:outline-none focus:border-accent"
					>
						<option value="standard_user">StandardUser — Media playback & permitted roots</option>
						<option value="guest_user">GuestUser — Restricted read-only guest access</option>
						<option value="host_admin">HostAdmin — Manage storage nodes & transcodes</option>
						<option value="super_admin">SuperAdmin — Full Hub & RBAC administration</option>
					</select>
				</div>
				<div>
					<label class="block text-xs font-medium text-ink-secondary mb-1" for="create-user-profile">Default Profile Name (optional)</label>
					<input
						id="create-user-profile"
						type="text"
						bind:value={newProfileName}
						placeholder="Defaults to username"
						class="w-full px-3 py-2 bg-surface-elevated border border-edge rounded-xl text-xs text-ink focus:outline-none focus:border-accent"
					/>
				</div>
			</div>
			<div class="flex justify-end space-x-3 pt-2">
				<Button variant="ghost" type="button" onclick={() => (isCreateUserOpen = false)}>Cancel</Button>
				<Button variant="primary" type="submit" loading={adminStore.isMutatingUser === '__create__'}>
					Create {roleLabel(newRole)}
				</Button>
			</div>
		</form>
	</div>
{/if}

<!-- Reset Password Modal -->
{#if resetPasswordTarget}
	<div
		class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 backdrop-blur-sm animate-fade-in"
		role="dialog"
		aria-modal="true"
		aria-label="Reset Password"
		use:focusTrap={{ onClose: () => (resetPasswordTarget = null) }}
	>
		<form class="w-full max-w-md bg-surface border border-edge rounded-2xl p-6 shadow-2xl space-y-4" onsubmit={submitResetPassword}>
			<h3 class="text-base font-bold text-ink">Reset Password — {resetPasswordTarget.username}</h3>
			<p class="text-xs text-ink-muted">
				Setting a new password immediately revokes all active sessions for this user.
			</p>
			<div>
				<label class="block text-xs font-medium text-ink-secondary mb-1" for="reset-user-password">New Password</label>
				<input
					id="reset-user-password"
					type="password"
					required
					minlength="8"
					bind:value={resetPasswordValue}
					placeholder="Enter strong new password"
					class="w-full px-3 py-2 bg-surface-elevated border border-edge rounded-xl text-xs text-ink focus:outline-none focus:border-accent"
				/>
			</div>
			<div class="flex justify-end space-x-3 pt-2">
				<Button variant="ghost" type="button" onclick={() => (resetPasswordTarget = null)}>Cancel</Button>
				<Button variant="primary" type="submit" loading={adminStore.isMutatingUser === resetPasswordTarget.id}>
					Save Password
				</Button>
			</div>
		</form>
	</div>
{/if}

<!-- Delete User Confirmation Modal -->
{#if deleteUserTarget}
	<div
		class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 backdrop-blur-sm animate-fade-in"
		role="dialog"
		aria-modal="true"
		aria-label="Delete Account"
		use:focusTrap={{ onClose: () => (deleteUserTarget = null) }}
	>
		<div class="w-full max-w-md bg-surface border border-edge rounded-2xl p-6 shadow-2xl space-y-4">
			<h3 class="text-base font-bold text-ink">Delete Account '{deleteUserTarget.username}'?</h3>
			<p class="text-xs text-ink-muted leading-relaxed">
				This permanently removes the user account, its household profiles, and revokes all active tokens.
			</p>
			<div class="flex justify-end space-x-3 pt-2">
				<Button variant="ghost" onclick={() => (deleteUserTarget = null)}>Cancel</Button>
				<Button
					variant="danger"
					loading={adminStore.isMutatingUser === deleteUserTarget.id}
					onclick={async () => {
						if (!deleteUserTarget) return;
						const id = deleteUserTarget.id;
						const ok = await adminStore.deleteUser(id);
						if (ok) deleteUserTarget = null;
					}}
				>
					Confirm Delete
				</Button>
			</div>
		</div>
	</div>
{/if}

<!-- Clear Cache Confirmation Modal -->
{#if isClearCacheConfirmOpen}
	<div
		class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 backdrop-blur-sm animate-fade-in"
		role="dialog"
		aria-modal="true"
		aria-label="Clear System Caches"
		use:focusTrap={{ onClose: () => { isClearCacheConfirmOpen = false; } }}
	>
		<div class="w-full max-w-md bg-surface border border-edge rounded-2xl p-6 shadow-2xl space-y-4">
			<h3 class="text-base font-bold text-ink">Clear System Caches & Scratch?</h3>
			<p class="text-xs text-ink-muted leading-relaxed">
				This will terminate idle streaming sessions, purge all temporary HLS chunks in `.umh-scratch`, and reclaim host disk quota. Active media streams will not be interrupted.
			</p>
			<div class="flex justify-end space-x-3 pt-2">
				<Button variant="ghost" onclick={() => { isClearCacheConfirmOpen = false; }}>Cancel</Button>
				<Button
					variant="danger"
					loading={adminStore.isClearingCaches}
					onclick={async () => {
						isClearCacheConfirmOpen = false;
						await adminStore.clearCaches();
					}}
				>
					Confirm Purge
				</Button>
			</div>
		</div>
	</div>
{/if}

<!-- Restart Host Confirmation Modal -->
{#if isRestartConfirmOpen}
	<div
		class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 backdrop-blur-sm animate-fade-in"
		role="dialog"
		aria-modal="true"
		aria-label="Schedule Server Restart"
		use:focusTrap={{ onClose: () => { isRestartConfirmOpen = false; } }}
	>
		<div class="w-full max-w-md bg-surface border border-edge rounded-2xl p-6 shadow-2xl space-y-4">
			<h3 class="text-base font-bold text-ink">Schedule Server Restart?</h3>
			<p class="text-xs text-ink-muted leading-relaxed">
				The Universal Media Hub host daemon will schedule an orderly shutdown and reboot in 5 seconds. All active client sessions will temporarily disconnect and automatically reconnect.
			</p>
			<div class="flex justify-end space-x-3 pt-2">
				<Button variant="ghost" onclick={() => { isRestartConfirmOpen = false; }}>Cancel</Button>
				<Button
					variant="danger"
					loading={adminStore.isRestarting}
					onclick={async () => {
						isRestartConfirmOpen = false;
						await adminStore.scheduleRestart();
					}}
				>
					Confirm Restart
				</Button>
			</div>
		</div>
	</div>
{/if}
