<script lang="ts">
	import { storage, formatBytes } from '$lib/stores/storage.svelte';
	import { auth } from '$lib/stores/auth.svelte';
	import Button from '$lib/components/Button.svelte';
	import Card from '$lib/components/Card.svelte';
	import Badge from '$lib/components/Badge.svelte';
	import StorageStatusBadge from './StorageStatusBadge.svelte';
	import StorageTelemetryGauges from './StorageTelemetryGauges.svelte';
	import StorageAnalyticsPanel from './StorageAnalyticsPanel.svelte';
	import FederationPanel from './FederationPanel.svelte';
	import StorageOnboardingGuide from './StorageOnboardingGuide.svelte';
	import EnrollRootModal from './EnrollRootModal.svelte';
	import EditRootModal from './EditRootModal.svelte';
	import RootAclModal from './RootAclModal.svelte';
	import RemoteAgentWizardModal from './RemoteAgentWizardModal.svelte';
	import AddCloudBucketModal from './AddCloudBucketModal.svelte';
	import { focusTrap } from '$lib/actions/focusTrap';
	import {
		formatProviderBadge,
		type CloudProbeResult,
		type CloudStorageRootView
	} from './cloudRootUtils';
	import { api } from '$lib/api/client';
	import { toast } from '$lib/stores/toast.svelte';
	import type { StorageRootStatus, StorageRootView } from '$lib/types/storage';

	interface Props {
		onOpenLogin?: () => void;
		onOpenBootstrap?: () => void;
	}

	let { onOpenLogin, onOpenBootstrap }: Props = $props();

	let searchQuery = $state('');
	let statusFilter = $state<string>('ALL');
	let isEnrollModalOpen = $state(false);
	let isRemoteAgentWizardOpen = $state(false);
	let isCloudBucketModalOpen = $state(false);
	let isEditModalOpen = $state(false);
	let isAclModalOpen = $state(false);
	let showGuide = $state(false);
	let selectedRootForEdit = $state<StorageRootView | null>(null);
	let selectedRootForAcl = $state<StorageRootView | null>(null);
	let unmountingRootId = $state<string | null>(null);

	let cloudRoots = $state<CloudStorageRootView[]>([]);
	let cloudProbing = $state<Record<string, boolean>>({});
	let cloudDeleting = $state<string | null>(null);

	async function refreshCloudRoots() {
		try {
			const list = await api.get<CloudStorageRootView[]>('/api/v1/storage/cloud-roots');
			if (Array.isArray(list)) {
				cloudRoots = list;
			}
		} catch {
			// Ignore transient load error when offline or unauthenticated
		}
	}

	async function handleProbeCloudRoot(rootId: string) {
		cloudProbing = { ...cloudProbing, [rootId]: true };
		try {
			const res = await api.post<CloudProbeResult>(
				`/api/v1/storage/cloud-roots/${encodeURIComponent(rootId)}/probe`
			);
			await refreshCloudRoots();
			if (res.reachable) {
				toast.success('Cloud Bucket Healthy', res.message);
			} else {
				toast.warning('Cloud Bucket Unreachable', res.message);
			}
		} catch (err: any) {
			toast.danger('Cloud Probe Failed', err?.message || 'Unable to probe cloud bucket');
		} finally {
			const next = { ...cloudProbing };
			delete next[rootId];
			cloudProbing = next;
		}
	}

	async function handleDeleteCloudRoot(rootId: string) {
		if (!confirm('Remove this cloud storage root and shred its encrypted credentials from SQLite?')) {
			return;
		}
		cloudDeleting = rootId;
		try {
			await api.delete(`/api/v1/storage/cloud-roots/${encodeURIComponent(rootId)}`);
			cloudRoots = cloudRoots.filter((c) => c.root_id !== rootId);
			toast.success('Cloud Root Removed', 'Encrypted credentials shredded from SQLite');
		} catch (err: any) {
			toast.danger('Delete Failed', err?.message || 'Unable to remove cloud root');
		} finally {
			cloudDeleting = null;
		}
	}

	// Refresh enrolled storage roots on mount and immediately after login
	$effect(() => {
		if (auth.isAuthenticated) {
			storage.refresh().catch(() => {});
			void refreshCloudRoots();
		}
	});

	let filteredRoots = $derived(
		storage.roots.filter((root) => {
			if (statusFilter !== 'ALL' && root.status !== statusFilter) {
				return false;
			}
			if (!searchQuery.trim()) return true;
			const q = searchQuery.toLowerCase().trim();
			return (
				root.name.toLowerCase().includes(q) ||
				root.canonical_host_path.toLowerCase().includes(q) ||
				root.storage_class.toLowerCase().includes(q)
			);
		})
	);

	function openEditModal(root: StorageRootView) {
		selectedRootForEdit = root;
		isEditModalOpen = true;
	}

	function openAclModal(root: StorageRootView) {
		selectedRootForAcl = root;
		isAclModalOpen = true;
	}

	async function handleUnmount(rootId: string) {
		if (confirm('Are you sure you want to unmount this storage root? Files on disk will remain intact.')) {
			unmountingRootId = rootId;
			try {
				await storage.unmountRoot(rootId);
			} finally {
				unmountingRootId = null;
			}
		}
	}
</script>

<div class="flex flex-col gap-6">
	<!-- Section Header -->
	<div class="flex flex-col sm:flex-row items-start sm:items-center justify-between gap-4">
		<div class="flex flex-col gap-1">
			<div class="flex items-center gap-2.5">
				<div class="w-9 h-9 rounded-xl bg-emerald-500/10 border border-emerald-500/25 flex items-center justify-center text-emerald-700 dark:text-emerald-400">
					<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 7v10c0 2.21 3.582 4 8 4s8-1.79 8-4V7M4 7c0 2.21 3.582 4 8 4s8-1.79 8-4M4 7c0-2.21 3.582-4 8-4s8 1.79 8 4m0 5c0 2.21-3.582 4-8 4s-8-1.79-8-4" />
					</svg>
				</div>
				<div>
					<h2 class="text-xl sm:text-2xl font-bold tracking-tight text-ink flex flex-wrap items-center gap-2">
						Storage Studio Manager
						<Badge variant="success">VFS Engine</Badge>
					</h2>
					<p class="text-xs text-ink-muted">
						Directory containment sandboxing, 7-state lifecycle tracking, and capacity telemetry
					</p>
				</div>
			</div>
		</div>

		<div class="flex flex-wrap items-center gap-2 sm:gap-3 w-full sm:w-auto">
			<Button
				variant="ghost"
				onclick={() => (showGuide = !showGuide)}
			>
				<svg class="w-4 h-4 text-accent" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M13 16h-1v-4h-1m1-4h.01M21 12a9 9 0 11-18 0 9 9 0 0118 0z" />
				</svg>
				{showGuide ? 'Hide Onboarding Guide' : 'Device Onboarding Guide'}
			</Button>

			<Button
				variant="ghost"
				onclick={() => {
					storage.refresh();
					void refreshCloudRoots();
				}}
				loading={storage.isLoading}
			>
				<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 4v5h.582m15.356 2A8.001 8.001 0 004.582 9m0 0H9m11 11v-5h-.581m0 0a8.003 8.003 0 01-15.357-2m15.357 2H15" />
				</svg>
				Refresh
			</Button>

			{#if auth.isAdmin}
				<Button
					variant="secondary"
					onclick={() => (isCloudBucketModalOpen = true)}
					data-testid="add-cloud-bucket-btn"
				>
					<svg class="w-4 h-4 text-sky-400" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M3 15a4 4 0 004 4h9a5 5 0 10-.1-9.999 5.002 5.002 0 10-9.78 2.096A4.001 4.001 0 003 15z" />
					</svg>
					Add Cloud Bucket
				</Button>

				<Button
					variant="secondary"
					onclick={() => (isRemoteAgentWizardOpen = true)}
					data-testid="add-remote-device-btn"
				>
					<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M8.684 13.342C8.886 12.938 9 12.482 9 12c0-.482-.114-.938-.316-1.342m0 2.684a3 3 0 110-2.684m0 2.684l6.632 3.316m-6.632-6l6.632-3.316m0 0a3 3 0 105.367-2.684 3 3 0 00-5.367 2.684zm0 9.316a3 3 0 105.368 2.684 3 3 0 00-5.368-2.684z" />
					</svg>
					Add Remote Device
				</Button>
			{/if}

			<Button variant="primary" onclick={() => (isEnrollModalOpen = true)}>
				<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 4v16m8-8H4" />
				</svg>
				Enroll Storage Root
			</Button>
		</div>
	</div>

	<!-- Telemetry, Connected Nodes & Enrolled Roots Render Immediately Above the Fold -->

	<!-- Storage Telemetry Overview Gauges -->
	<StorageTelemetryGauges />

	<!-- Real OS Drive Capacity & File-Type Analytics Dashboard -->
	{#if storage.roots.length > 0}
		<StorageAnalyticsPanel />
	{/if}

	<!-- Multi-Node Storage Federation Panel -->
	{#if auth.isAuthenticated}
		<FederationPanel />
	{/if}

	<!-- Filter & Search Bar -->
	<Card class="flex flex-col sm:flex-row items-center justify-between gap-4 p-3 bg-surface/80">
		<div class="flex items-center gap-3 w-full sm:w-auto flex-1 max-w-md">
			<div class="relative w-full">
				<svg class="w-4 h-4 text-ink-muted absolute left-3.5 top-1/2 -translate-y-1/2" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z" />
				</svg>
				<input
					type="text"
					bind:value={searchQuery}
					aria-label="Filter storage roots"
					placeholder="Filter roots by name, path, or tier..."
					class="w-full pl-10 pr-4 py-2 rounded-xl bg-surface-elevated border border-edge text-xs text-ink placeholder-ink-muted focus:outline-none focus:border-accent focus:ring-1 focus:ring-accent"
				/>
			</div>
		</div>

		<div class="flex items-center gap-3 w-full sm:w-auto justify-end">
			<div class="flex items-center gap-2 text-xs text-ink-muted">
				<span>Status:</span>
				<select
					bind:value={statusFilter}
					aria-label="Filter roots by status"
					class="px-3 py-1.5 rounded-xl bg-surface-elevated border border-edge text-xs text-ink focus:outline-none focus:border-accent"
				>
					<option value="ALL">All Statuses ({storage.totalRoots})</option>
					<option value="Active">Active ({storage.activeRoots.length})</option>
					<option value="Syncing">Syncing</option>
					<option value="Degraded">Degraded ({storage.degradedRoots.length})</option>
					<option value="Suspended">Suspended</option>
					<option value="Offline">Offline ({storage.offlineRoots.length})</option>
					<option value="ReadOnlyLocked">Hardware Read-Only</option>
					<option value="Revoked">Revoked</option>
				</select>
			</div>
		</div>
	</Card>

	<!-- Storage Roots Grid / List -->
	{#if storage.isLoading && storage.roots.length === 0}
		<div class="py-16 flex flex-col items-center justify-center gap-3 text-ink-muted">
			<div class="w-8 h-8 rounded-full border-2 border-accent border-t-transparent animate-spin"></div>
			<span class="text-xs">Loading storage roots and volume telemetry...</span>
		</div>
	{:else if filteredRoots.length === 0}
		<Card class="flex flex-col items-center justify-center gap-4 py-16 text-center">
			<div class="w-16 h-16 rounded-2xl bg-surface-elevated border border-edge flex items-center justify-center text-ink-muted">
				<svg class="w-8 h-8" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 7v10c0 2.21 3.582 4 8 4s8-1.79 8-4V7M4 7c0 2.21 3.582 4 8 4s8-1.79 8-4M4 7c0-2.21 3.582-4 8-4s8 1.79 8 4m0 5c0 2.21-3.582 4-8 4s-8-1.79-8-4" />
				</svg>
			</div>
			<div class="flex flex-col gap-1 max-w-md">
				<h3 class="text-lg font-bold text-ink">No Storage Roots Found</h3>
				<p class="text-xs text-ink-muted leading-relaxed">
					{#if searchQuery || statusFilter !== 'ALL'}
						No storage roots match your active filter criteria. Try resetting your search query or filter.
					{:else}
						No storage directories have been enrolled into the Universal File System. Enroll a host volume to begin media indexing and remote file access.
					{/if}
				</p>
			</div>
			{#if !searchQuery && statusFilter === 'ALL'}
				<div class="flex flex-wrap items-center justify-center gap-3">
					{#if auth.isAdmin}
				<Button
					variant="secondary"
					onclick={() => (isCloudBucketModalOpen = true)}
				>
					<svg class="w-4 h-4 text-sky-400" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M3 15a4 4 0 004 4h9a5 5 0 10-.1-9.999 5.002 5.002 0 10-9.78 2.096A4.001 4.001 0 003 15z" />
					</svg>
					Add Cloud Bucket (R2 / S3 / B2 / WebDAV)
				</Button>
				<Button
					variant="secondary"
					onclick={() => (isRemoteAgentWizardOpen = true)}
					data-testid="add-remote-device-btn"
				>
					<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M8.684 13.342C8.886 12.938 9 12.482 9 12c0-.482-.114-.938-.316-1.342m0 2.684a3 3 0 110-2.684m0 2.684l6.632 3.316m-6.632-6l6.632-3.316m0 0a3 3 0 105.367-2.684 3 3 0 00-5.367 2.684zm0 9.316a3 3 0 105.368 2.684 3 3 0 00-5.368-2.684z" />
					</svg>
					Add Remote Device
				</Button>
			{/if}

			<Button variant="primary" onclick={() => (isEnrollModalOpen = true)}>
						<svg class="w-4 h-4 mr-1.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 4v16m8-8H4" />
						</svg>
						Enroll Your First Storage Root
					</Button>
					<Button variant="outline" onclick={() => (showGuide = !showGuide)}>
						<svg class="w-4 h-4 mr-1.5 text-accent" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 6.253v13m0-13C10.832 5.477 9.246 5 7.5 5S4.168 5.477 3 6.253v13C4.168 18.477 5.754 18 7.5 18s3.332.477 4.5 1.253m0-13C13.168 5.477 14.754 5 16.5 5c1.747 0 3.332.477 4.5 1.253v13C19.832 18.477 18.247 18 16.5 18c-1.746 0-3.332.477-4.5 1.253" />
						</svg>
						{showGuide ? 'Hide Onboarding Guide' : 'Read Onboarding Guide'}
					</Button>
				</div>
			{/if}
		</Card>
	{:else}
		<div class="grid grid-cols-1 md:grid-cols-2 gap-5">
			{#each filteredRoots as root (root.root_id)}
				{@const isProbing = !!storage.probingRoots[root.root_id]}
				{@const probeResult = storage.probeResults[root.root_id]}
				{@const barColor =
					root.usage_percentage > 90
						? 'bg-rose-500'
						: root.usage_percentage > 75
							? 'bg-amber-500'
							: 'bg-emerald-500'}

				<Card hover={true} class="flex flex-col justify-between gap-5 p-6 border-edge bg-surface">
					<!-- Card Header -->
					<div class="flex flex-col gap-3">
						<div class="flex items-start justify-between gap-3">
							<div class="flex flex-col gap-1 min-w-0">
								<h3 class="text-lg font-bold text-ink tracking-tight truncate">
									{root.name}
								</h3>
								<div class="flex items-center gap-2 text-xs text-ink-muted font-mono truncate">
									<svg class="w-3.5 h-3.5 text-ink-muted flex-shrink-0" fill="none" stroke="currentColor" viewBox="0 0 24 24">
										<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M3 7v10a2 2 0 002 2h14a2 2 0 002-2V9a2 2 0 00-2-2h-6l-2-2H5a2 2 0 00-2 2z" />
									</svg>
									<span class="truncate" title={root.canonical_host_path}>
										{root.canonical_host_path}
									</span>
								</div>
							</div>

							<!-- 7-State Lifecycle Badge -->
							<StorageStatusBadge status={root.status} />
						</div>

						<!-- Tags Row -->
						<div class="flex flex-wrap items-center gap-2">
							{#if root.is_remote}
								<Badge variant={root.status === 'Offline' ? 'danger' : 'info'} size="sm">
									Remote Node: {root.node_name || 'Peer'}
								</Badge>
							{/if}
							<Badge variant="neutral" size="sm">
								Tier: {root.storage_class}
							</Badge>
							<Badge variant={root.access_mode === 'ReadWrite' ? 'info' : 'warning'} size="sm">
								{root.access_mode === 'ReadWrite' ? 'Read-Write' : 'Read-Only (Lock)'}
							</Badge>
							{#if root.versioning_enabled}
								<Badge variant="success" size="sm">
									.umh-versions active
								</Badge>
							{/if}
							{#if root.quota_bytes}
								<Badge variant="neutral" size="sm">
									Quota: {formatBytes(root.quota_bytes)}
								</Badge>
							{/if}
						</div>
					</div>

					<!-- Capacity Progress Bar -->
					<div class="flex flex-col gap-2 p-3.5 rounded-xl bg-surface-inset border border-edge">
						<div class="flex items-center justify-between text-xs">
							<span class="font-semibold text-ink-secondary">
								{formatBytes(root.used_bytes)} used
							</span>
							<span class="text-ink-muted font-mono">
								{root.usage_percentage.toFixed(1)}% of {formatBytes(root.total_bytes)}
							</span>
						</div>

						<div class="w-full h-2.5 bg-surface-elevated rounded-full overflow-hidden p-0.5 border border-edge">
							<div
								class="h-full rounded-full transition-all duration-500 {barColor}"
								style="width: {Math.min(100, Math.max(0, root.usage_percentage))}%"
							></div>
						</div>

						<div class="flex items-center justify-between text-[11px] text-ink-muted">
							<span>{formatBytes(root.available_bytes)} free space</span>
							{#if root.quota_bytes}
								<span>Quota constrained</span>
							{:else}
								<span>Physical volume capacity</span>
							{/if}
						</div>
					</div>

					<!-- Probe Diagnostics Result (if available) -->
					{#if probeResult}
						<div class="p-3 rounded-lg border {probeResult.accessible ? 'border-emerald-500/25 bg-emerald-500/10 text-emerald-700 dark:text-emerald-300' : 'border-red-500/25 bg-red-500/10 text-red-700 dark:text-red-300'} text-xs flex items-center justify-between gap-3">
							<div class="flex items-center gap-2 min-w-0">
								<svg class="w-4 h-4 flex-shrink-0" fill="none" stroke="currentColor" viewBox="0 0 24 24">
									<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M13 10V3L4 14h7v7l9-11h-7z" />
								</svg>
								<span class="truncate">{probeResult.message}</span>
							</div>
							<span class="font-mono text-[11px] flex-shrink-0">
								{probeResult.latency_ms.toFixed(1)} ms
							</span>
						</div>
					{/if}

					<!-- Action Buttons -->
					<div class="flex items-center justify-between pt-3 border-t border-edge">
						<Button
							variant="ghost"
							size="sm"
							onclick={() => storage.probeRoot(root.root_id)}
							loading={isProbing}
						>
							<svg class="w-3.5 h-3.5 text-accent" fill="none" stroke="currentColor" viewBox="0 0 24 24">
								<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M9 12l2 2 4-4m6 2a9 9 0 11-18 0 9 9 0 0118 0z" />
							</svg>
							Probe Health
						</Button>

						{#if auth.isAdmin}
							<div class="flex items-center gap-2">
								{#if auth.isSuperAdmin}
									<Button
										variant="secondary"
										size="sm"
										onclick={() => openAclModal(root)}
									>
										ACL
									</Button>
								{/if}
								{#if !root.is_remote}
									<Button
										variant="outline"
										size="sm"
										onclick={() => openEditModal(root)}
									>
										Edit
									</Button>
									<Button
										variant="danger"
										size="sm"
										onclick={() => handleUnmount(root.root_id)}
										loading={unmountingRootId === root.root_id}
									>
										Unmount
									</Button>
								{/if}
							</div>
						{/if}
					</div>
				</Card>
			{/each}
		</div>
	{/if}

	<!-- Native Cloud Buckets & WebDAV Shares (OpenDAL + AEAD Encrypted Credentials) -->
	{#if cloudRoots.length > 0}
		<div class="flex flex-col gap-3">
			<div class="flex items-center justify-between">
				<h3 class="text-sm font-bold uppercase tracking-wider text-ink-secondary flex items-center gap-2">
					Cloud Buckets &amp; Shares (Apache OpenDAL)
					<Badge variant="info" size="sm">{cloudRoots.length}</Badge>
				</h3>
				{#if auth.isAdmin}
					<Button variant="ghost" size="sm" onclick={() => (isCloudBucketModalOpen = true)}>
						+ Add Cloud Bucket
					</Button>
				{/if}
			</div>

			<div class="grid grid-cols-1 md:grid-cols-2 gap-5" data-testid="cloud-roots-grid">
				{#each cloudRoots as cloud (cloud.root_id)}
					<Card hover={true} class="flex flex-col justify-between gap-4 p-5 border-edge bg-surface">
						<div class="flex flex-col gap-2.5">
							<div class="flex items-start justify-between gap-3">
								<div class="min-w-0">
									<h4 class="text-base font-bold text-ink truncate">{cloud.name}</h4>
									<p class="text-xs font-mono text-ink-muted truncate" title={cloud.target_summary}>
										{cloud.target_summary}{cloud.root_prefix !== '/' ? cloud.root_prefix : ''}
									</p>
								</div>
								<StorageStatusBadge status={(cloud.status as StorageRootStatus) || 'Active'} />
							</div>

							<div class="flex flex-wrap items-center gap-2">
								<Badge variant="info" size="sm">{formatProviderBadge(cloud.provider)}</Badge>
								{#if cloud.encrypted_at_rest}
									<Badge variant="success" size="sm">Encrypted Seed AEAD</Badge>
								{/if}
								<Badge variant={cloud.access_mode === 'ReadWrite' ? 'info' : 'warning'} size="sm">
									{cloud.access_mode === 'ReadWrite' ? 'Read-Write' : 'Read-Only'}
								</Badge>
								<Badge variant="neutral" size="sm">{cloud.credential_hint}</Badge>
							</div>
						</div>

						{#if cloud.last_probe_message}
							<div class="p-2.5 rounded-lg border text-xs flex items-center justify-between gap-3 {cloud.status === 'Active'
								? 'border-emerald-500/25 bg-emerald-500/10 text-emerald-300'
								: 'border-amber-500/25 bg-amber-500/10 text-amber-300'}">
								<span class="truncate">{cloud.last_probe_message}</span>
								{#if cloud.last_probe_latency_ms !== null}
									<span class="font-mono text-[11px] flex-shrink-0">{cloud.last_probe_latency_ms} ms</span>
								{/if}
							</div>
						{/if}

						{#if auth.isAdmin}
							<div class="flex items-center justify-between pt-3 border-t border-edge">
								<Button
									variant="ghost"
									size="sm"
									onclick={() => handleProbeCloudRoot(cloud.root_id)}
									loading={!!cloudProbing[cloud.root_id]}
								>
									Probe Health
								</Button>
								<Button
									variant="danger"
									size="sm"
									onclick={() => handleDeleteCloudRoot(cloud.root_id)}
									loading={cloudDeleting === cloud.root_id}
								>
									Remove
								</Button>
							</div>
						{/if}
					</Card>
				{/each}
			</div>
		</div>
	{/if}
</div>

<!-- Modals -->
<EnrollRootModal
	isOpen={isEnrollModalOpen}
	onClose={() => (isEnrollModalOpen = false)}
	onSuccess={() => storage.refresh()}
	{onOpenLogin}
/>

<EditRootModal
	root={selectedRootForEdit}
	isOpen={isEditModalOpen}
	onClose={() => {
		isEditModalOpen = false;
		selectedRootForEdit = null;
	}}
	onSuccess={() => storage.refresh()}
/>

<RootAclModal
	root={selectedRootForAcl}
	isOpen={isAclModalOpen}
	onClose={() => {
		isAclModalOpen = false;
		selectedRootForAcl = null;
	}}
/>

<RemoteAgentWizardModal
	isOpen={isRemoteAgentWizardOpen}
	onClose={() => (isRemoteAgentWizardOpen = false)}
	onPaired={() => void storage.refreshFederation(auth.isAdmin)}
/>

<AddCloudBucketModal
	isOpen={isCloudBucketModalOpen}
	onClose={() => (isCloudBucketModalOpen = false)}
	onSuccess={() => void refreshCloudRoots()}
/>

<!-- Collapsible Slide-Over Drawer for Storage Onboarding & Setup Guide (Subphase 4.1.2) -->
{#if showGuide}
	<div
		class="fixed inset-0 z-50 flex justify-end bg-black/75 backdrop-blur-sm animate-in fade-in duration-150"
		role="dialog"
		aria-modal="true"
		aria-label="Storage Device Onboarding & Setup Guide"
		use:focusTrap={{ onClose: () => (showGuide = false) }}
		data-testid="storage-onboarding-drawer"
	>
		<!-- Clickable backdrop area -->
		<button
			type="button"
			aria-label="Close onboarding drawer"
			onclick={() => (showGuide = false)}
			class="flex-1 h-full cursor-default"
		></button>

		<div class="w-full max-w-2xl h-full bg-surface border-l border-edge shadow-2xl flex flex-col overflow-hidden">
			<div class="flex items-center justify-between px-5 py-4 border-b border-edge bg-surface-elevated shrink-0">
				<div class="flex items-center gap-2.5">
					<Badge variant="info" size="sm">Setup Guide</Badge>
					<h3 class="text-sm sm:text-base font-bold text-ink">
						Storage Device Onboarding &amp; Setup Guide
					</h3>
				</div>
				<button
					type="button"
					onclick={() => (showGuide = false)}
					aria-label="Close onboarding guide drawer"
					class="p-1.5 rounded-lg text-ink-muted hover:text-ink hover:bg-surface-inset transition-colors"
				>
					<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12" />
					</svg>
				</button>
			</div>

			<div class="flex-1 overflow-y-auto p-4 sm:p-5">
				<StorageOnboardingGuide
					onOpenEnroll={() => {
						showGuide = false;
						isEnrollModalOpen = true;
					}}
					{onOpenLogin}
					{onOpenBootstrap}
				/>
			</div>
		</div>
	</div>
{/if}
