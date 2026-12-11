<script lang="ts">
	import { storage, formatBytes } from '$lib/stores/storage.svelte';
	import { files } from '$lib/stores/files.svelte';
	import Card from '$lib/components/Card.svelte';
	import Badge from '$lib/components/Badge.svelte';
	import Button from '$lib/components/Button.svelte';

	$effect(() => {
		if (storage.roots.length > 0 && !storage.analytics && !storage.isAnalyticsLoading) {
			void storage.refreshAnalytics(false).catch(() => {});
		}
	});

	const CATEGORY_COLORS: Record<string, string> = {
		video: 'bg-sky-500',
		image: 'bg-emerald-500',
		audio: 'bg-violet-500',
		document: 'bg-amber-500',
		code_text: 'bg-cyan-500',
		archive: 'bg-rose-500',
		other: 'bg-slate-400'
	};

	const CATEGORY_DOT_COLORS: Record<string, string> = {
		video: 'bg-sky-500',
		image: 'bg-emerald-500',
		audio: 'bg-violet-500',
		document: 'bg-amber-500',
		code_text: 'bg-cyan-500',
		archive: 'bg-rose-500',
		other: 'bg-slate-400'
	};

	function openFileInExplorer(rootId: string, fullPath: string) {
		const idx = fullPath.lastIndexOf('/');
		const dir = idx > 0 ? fullPath.slice(0, idx) : '/';
		void files.leftPane.navigateTo(rootId, dir).catch(() => {});
		window.location.hash = '#files';
	}
</script>

<Card class="flex flex-col gap-5 p-5 border-edge bg-surface">
	<div class="flex flex-col sm:flex-row sm:items-center justify-between gap-3">
		<div class="flex flex-col gap-1">
			<div class="flex flex-wrap items-center gap-2">
				<h3 class="text-base sm:text-lg font-bold text-ink tracking-tight">
					Storage Analytics &amp; Real OS Drive Capacity
				</h3>
				{#if storage.analytics}
					<Badge variant={storage.analytics.cache_hit ? 'success' : 'info'} size="sm">
						{storage.analytics.cache_hit ? 'Cached' : 'Fresh Scan'} • {storage.analytics.compute_ms} ms
					</Badge>
				{/if}
			</div>
			<p class="text-xs text-ink-muted">
				Deduplicated OS volume metrics, category distribution, largest files, and BLAKE3 duplicate candidates
			</p>
		</div>

		<Button
			variant="outline"
			size="sm"
			loading={storage.isAnalyticsLoading}
			onclick={() => void storage.refreshAnalytics(true)}
		>
			Re-Analyze Volumes
		</Button>
	</div>

	{#if storage.isAnalyticsLoading && !storage.analytics}
		<div class="py-10 flex items-center justify-center gap-3 text-xs text-ink-muted">
			<div class="w-5 h-5 rounded-full border-2 border-accent border-t-transparent animate-spin"></div>
			<span>Scanning enrolled volumes &amp; OS disk capacity...</span>
		</div>
	{:else if storage.analytics}
		{@const analytics = storage.analytics}
		<!-- Physical OS Drives -->
		{#if analytics.physical_volumes.length > 0}
			<div class="flex flex-col gap-2">
				<div class="flex items-center justify-between text-xs">
					<span class="font-semibold text-ink uppercase tracking-wider">Physical OS Volumes ({analytics.physical_volumes.length})</span>
					<span class="text-ink-muted font-mono">
						Total OS Pool: {formatBytes(analytics.summary.physical_used_bytes)} / {formatBytes(analytics.summary.physical_total_bytes)}
					</span>
				</div>
				<div class="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-3">
					{#each analytics.physical_volumes as vol (vol.volume_key)}
						<div class="p-3.5 rounded-xl bg-surface-inset border border-edge flex flex-col gap-2">
							<div class="flex items-center justify-between text-xs">
								<span class="font-bold font-mono text-ink truncate">{vol.volume_key}</span>
								<Badge variant={vol.usage_percentage > 90 ? 'danger' : vol.usage_percentage > 75 ? 'warning' : 'success'} size="sm">
									{vol.usage_percentage.toFixed(1)}%
								</Badge>
							</div>
							<div class="w-full h-2 bg-surface-elevated rounded-full overflow-hidden border border-edge">
								<div
									class="h-full rounded-full {vol.usage_percentage > 90 ? 'bg-rose-500' : vol.usage_percentage > 75 ? 'bg-amber-500' : 'bg-emerald-500'}"
									style="width: {Math.min(100, Math.max(0, vol.usage_percentage))}%"
								></div>
							</div>
							<div class="flex items-center justify-between text-[11px] text-ink-muted font-mono">
								<span>{formatBytes(vol.used_bytes)} used</span>
								<span>{formatBytes(vol.available_bytes)} free of {formatBytes(vol.total_bytes)}</span>
							</div>
						</div>
					{/each}
				</div>
			</div>
		{/if}

		<!-- File Type Breakdown Bar & Legend -->
		<div class="flex flex-col gap-3 p-4 rounded-xl bg-surface-inset border border-edge">
			<div class="flex flex-wrap items-center justify-between gap-2 text-xs">
				<span class="font-semibold text-ink uppercase tracking-wider">
					File Type Breakdown ({analytics.summary.total_files.toLocaleString()} files • {formatBytes(analytics.summary.tree_used_bytes)} in vaults)
				</span>
				<span class="text-ink-muted">
					{analytics.summary.total_dirs.toLocaleString()} folders • {analytics.summary.duplicate_groups} duplicate groups ({formatBytes(analytics.summary.reclaimable_bytes)} reclaimable)
				</span>
			</div>

			{#if analytics.summary.tree_used_bytes > 0}
				<div class="w-full h-4 rounded-full overflow-hidden bg-surface-elevated border border-edge flex">
					{#each analytics.categories as cat}
						{#if cat.percentage > 0}
							<div
								class="h-full transition-all {CATEGORY_COLORS[cat.category] ?? 'bg-slate-400'}"
								style="width: {Math.max(1, cat.percentage)}%"
								title={`${cat.label}: ${formatBytes(cat.bytes)} (${cat.percentage.toFixed(1)}%)`}
							></div>
						{/if}
					{/each}
				</div>
			{/if}

			<div class="grid grid-cols-2 sm:grid-cols-4 lg:grid-cols-7 gap-2">
				{#each analytics.categories as cat}
					<div class="p-2.5 rounded-lg bg-surface border border-edge flex flex-col gap-1">
						<div class="flex items-center gap-1.5 text-[11px] font-semibold text-ink">
							<span class="w-2.5 h-2.5 rounded-full shrink-0 {CATEGORY_DOT_COLORS[cat.category] ?? 'bg-slate-400'}"></span>
							<span class="truncate">{cat.label}</span>
						</div>
						<span class="text-xs font-mono font-bold text-ink">{formatBytes(cat.bytes)}</span>
						<span class="text-[11px] text-ink-muted">{cat.file_count} files ({cat.percentage.toFixed(1)}%)</span>
					</div>
				{/each}
			</div>
		</div>

		<!-- Largest Files & Duplicate Candidates -->
		<div class="grid grid-cols-1 lg:grid-cols-2 gap-4">
			<!-- Largest Files -->
			<div class="p-4 rounded-xl bg-surface-inset border border-edge flex flex-col gap-3">
				<div class="flex items-center justify-between text-xs">
					<span class="font-semibold text-ink uppercase tracking-wider">Largest Files</span>
					<Badge variant="neutral" size="sm">Top {analytics.largest_files.length}</Badge>
				</div>

				{#if analytics.largest_files.length === 0}
					<p class="text-xs text-ink-muted py-4">No files found inside readable storage roots yet.</p>
				{:else}
					<div class="flex flex-col divide-y divide-edge max-h-72 overflow-y-auto">
						{#each analytics.largest_files as lf}
							<div class="py-2 flex items-center justify-between gap-3 text-xs">
								<div class="flex flex-col min-w-0">
									<span class="font-medium text-ink truncate" title={lf.path}>{lf.name}</span>
									<span class="text-[11px] text-ink-muted font-mono truncate">{lf.root_name}:{lf.path}</span>
								</div>
								<div class="flex items-center gap-2 shrink-0">
									<span class="font-mono font-semibold text-ink">{formatBytes(lf.size_bytes)}</span>
									<Button
										variant="ghost"
										size="sm"
										onclick={() => openFileInExplorer(lf.root_id, lf.path)}
									>
										Open
									</Button>
								</div>
							</div>
						{/each}
					</div>
				{/if}
			</div>

			<!-- Duplicate Candidates -->
			<div class="p-4 rounded-xl bg-surface-inset border border-edge flex flex-col gap-3">
				<div class="flex items-center justify-between text-xs">
					<span class="font-semibold text-ink uppercase tracking-wider">BLAKE3 Duplicate Candidates</span>
					<Badge variant={analytics.duplicate_candidates.length > 0 ? 'warning' : 'success'} size="sm">
						{formatBytes(analytics.summary.reclaimable_bytes)} Reclaimable
					</Badge>
				</div>

				{#if analytics.duplicate_candidates.length === 0}
					<p class="text-xs text-ink-muted py-4">No identical duplicate files detected across analyzed roots (files ≥ 1 KB).</p>
				{:else}
					<div class="flex flex-col gap-2.5 max-h-72 overflow-y-auto">
						{#each analytics.duplicate_candidates as dup}
							<div class="p-3 rounded-lg bg-surface border border-edge flex flex-col gap-1.5 text-xs">
								<div class="flex items-center justify-between gap-2">
									<span class="font-mono text-[11px] text-ink-muted truncate">
										BLAKE3 {dup.blake3_hash.slice(0, 16)}… • {dup.files.length} copies
									</span>
									<Badge variant="warning" size="sm">
										Save {formatBytes(dup.reclaimable_bytes)}
									</Badge>
								</div>
								<ul class="flex flex-col gap-1">
									{#each dup.files as f}
										<li class="flex items-center justify-between gap-2 text-[11px] font-mono text-ink-secondary">
											<span class="truncate">{f.root_name}:{f.path}</span>
											<button
												type="button"
												onclick={() => openFileInExplorer(f.root_id, f.path)}
												class="text-accent hover:underline shrink-0"
											>
												Locate
											</button>
										</li>
									{/each}
								</ul>
							</div>
						{/each}
					</div>
				{/if}
			</div>
		</div>
	{/if}
</Card>
