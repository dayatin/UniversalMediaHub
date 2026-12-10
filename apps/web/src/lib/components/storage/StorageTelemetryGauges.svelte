<script lang="ts">
	import { storage, formatBytes } from '$lib/stores/storage.svelte';
	import Card from '$lib/components/Card.svelte';
	import Badge from '$lib/components/Badge.svelte';

	let usagePercentage = $derived(storage.usagePercentage);
	let hasQuotaCap = $derived(storage.roots.some((r) => !!r.quota_bytes));
	let barColor = $derived(
		usagePercentage > 90
			? 'bg-rose-500'
			: usagePercentage > 75
				? 'bg-amber-500'
				: 'bg-emerald-500'
	);
</script>

<div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
	<!-- Total Storage Capacity & Usage Tile -->
	<Card class="flex flex-col justify-between gap-3 p-5 sm:col-span-2">
		<div class="flex items-center justify-between">
			<div class="flex items-center gap-2">
				<div class="w-8 h-8 rounded-lg bg-accent/10 border border-accent/25 flex items-center justify-center text-accent">
					<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 7v10c0 2.21 3.582 4 8 4s8-1.79 8-4V7M4 7c0 2.21 3.582 4 8 4s8-1.79 8-4M4 7c0-2.21 3.582-4 8-4s8 1.79 8 4m0 5c0 2.21-3.582 4-8 4s-8-1.79-8-4" />
					</svg>
				</div>
				<span class="text-xs font-semibold uppercase tracking-wider text-ink-muted">Total Capacity & Usage</span>
			</div>
			<Badge variant={usagePercentage > 90 ? 'danger' : usagePercentage > 75 ? 'warning' : 'success'}>
				{usagePercentage.toFixed(1)}% Used
			</Badge>
		</div>

		<div class="flex flex-col gap-2 pt-1">
			<div class="flex items-baseline justify-between text-xs text-ink-muted">
				<span class="text-2xl font-bold text-ink tracking-tight">
					{formatBytes(storage.totalUsedBytes)}
				</span>
				<span>of {formatBytes(storage.totalCapacityBytes)} total</span>
			</div>

			<!-- Visual Progress Bar -->
			<div class="w-full h-3 bg-surface-elevated rounded-full overflow-hidden p-0.5 border border-edge shadow-inner">
				<div
					class="h-full rounded-full transition-all duration-500 {barColor}"
					style="width: {Math.min(100, Math.max(0, usagePercentage))}%"
				></div>
			</div>

			<div class="flex items-center justify-between text-[11px] text-ink-muted">
				<span>{formatBytes(storage.totalAvailableBytes)} Available</span>
				<span>
					{#if hasQuotaCap && storage.physicalCapacityBytes > 0}
						Physical OS Drives: {formatBytes(storage.physicalCapacityBytes)}
					{:else}
						Physical OS Volume Telemetry
					{/if}
				</span>
			</div>
		</div>
	</Card>

	<!-- Online / Active Roots Tile -->
	<Card class="flex flex-col justify-between gap-3 p-5">
		<div class="flex items-center justify-between">
			<span class="text-xs font-semibold uppercase tracking-wider text-ink-muted">Active Roots</span>
			<div class="w-8 h-8 rounded-lg bg-emerald-500/10 border border-emerald-500/25 flex items-center justify-center text-emerald-700 dark:text-emerald-400">
				<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M9 12l2 2 4-4m6 2a9 9 0 11-18 0 9 9 0 0118 0z" />
				</svg>
			</div>
		</div>
		<div class="flex flex-col gap-1">
			<span class="text-2xl font-bold text-ink tracking-tight">
				{storage.activeRoots.length} <span class="text-xs font-normal text-ink-muted">/ {storage.totalRoots}</span>
			</span>
			<span class="text-xs text-ink-muted">Mounted and accessible</span>
		</div>
	</Card>

	<!-- Degraded & Offline Alerts Tile -->
	<Card class="flex flex-col justify-between gap-3 p-5">
		<div class="flex items-center justify-between">
			<span class="text-xs font-semibold uppercase tracking-wider text-ink-muted">Warnings / Offline</span>
			<div class="w-8 h-8 rounded-lg {storage.offlineRoots.length > 0 || storage.degradedRoots.length > 0 ? 'bg-amber-500/10 border border-amber-500/25 text-amber-700 dark:text-amber-400' : 'bg-surface-elevated text-ink-muted'} flex items-center justify-center">
				<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 9v2m0 4h.01m-6.938 4h13.856c1.54 0 2.502-1.667 1.732-3L13.732 4c-.77-1.333-2.694-1.333-3.464 0L3.34 16c-.77 1.333.192 3 1.732 3z" />
				</svg>
			</div>
		</div>
		<div class="flex flex-col gap-1">
			<span class="text-2xl font-bold {storage.offlineRoots.length > 0 || storage.degradedRoots.length > 0 ? 'text-status-warning' : 'text-ink-secondary'} tracking-tight">
				{storage.offlineRoots.length + storage.degradedRoots.length}
			</span>
			<span class="text-xs text-ink-muted">
				{storage.offlineRoots.length} offline, {storage.degradedRoots.length} degraded
			</span>
		</div>
	</Card>
</div>
