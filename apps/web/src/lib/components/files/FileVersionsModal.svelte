<script lang="ts">
	import Button from '$lib/components/Button.svelte';
	import Badge from '$lib/components/Badge.svelte';
	import { focusTrap } from '$lib/actions/focusTrap';
	import { formatBytes } from '$lib/stores/storage.svelte';
	import { filesApi } from '$lib/api/files';
	import { files } from '$lib/stores/files.svelte';
	import { toast } from '$lib/stores/toast.svelte';
	import type { FileMetadataResponse, FileVersionRecord } from '$lib/types/files';

	interface Props {
		rootId: string | null;
		path: string | null;
		isOpen: boolean;
		onClose: () => void;
	}

	let { rootId, path, isOpen, onClose }: Props = $props();

	let versions = $state<FileVersionRecord[]>([]);
	let liveMetadata = $state<FileMetadataResponse | null>(null);
	let selectedTimestampMs = $state<number | null>(null);
	let isLoading = $state(false);
	let isRestoring = $state<number | null>(null);
	let error = $state<string | null>(null);

	let selectedVersion = $derived(
		versions.find((v) => v.version_timestamp_ms === selectedTimestampMs) ?? versions[0] ?? null
	);

	let sizeDeltaBytes = $derived.by(() => {
		if (!liveMetadata || !selectedVersion) return 0;
		return selectedVersion.size_bytes - liveMetadata.size_bytes;
	});

	let hashesMatch = $derived.by(() => {
		if (!liveMetadata?.blake3_hex || !selectedVersion?.blake3_hash) return false;
		return liveMetadata.blake3_hex.toLowerCase() === selectedVersion.blake3_hash.toLowerCase();
	});

	$effect(() => {
		const open = isOpen;
		const rId = rootId;
		const p = path;
		if (open && rId && p) {
			void loadVersionsAndLiveMeta(rId, p);
		} else {
			versions = [];
			liveMetadata = null;
			selectedTimestampMs = null;
		}
	});

	async function loadVersionsAndLiveMeta(rId: string, p: string) {
		isLoading = true;
		error = null;
		try {
			const [verList, meta] = await Promise.all([
				filesApi.listVersions(rId, p),
				filesApi.getFileMetadata(rId, p).catch(() => null)
			]);
			versions = [...verList].sort((a, b) => b.version_timestamp_ms - a.version_timestamp_ms);
			liveMetadata = meta;
			selectedTimestampMs = versions[0]?.version_timestamp_ms ?? null;
		} catch (err: any) {
			error = err.message || 'Failed to list historical versions';
		} finally {
			isLoading = false;
		}
	}

	async function handleRestore(timestampMs: number) {
		if (!rootId || !path) return;
		isRestoring = timestampMs;
		try {
			await filesApi.restoreVersion({
				root_id: rootId,
				path,
				version_timestamp_ms: timestampMs
			});
			toast.success('Version Restored', 'Historical revision restored to active production');
			await Promise.all([files.refresh(), loadVersionsAndLiveMeta(rootId, path)]);
		} catch (err: any) {
			toast.danger('Restore Failed', err.message || 'Failed to restore version');
		} finally {
			isRestoring = null;
		}
	}

	function formatDelta(delta: number): string {
		if (delta === 0) return '0 B (Same size)';
		const sign = delta > 0 ? '+' : '-';
		return `${sign}${formatBytes(Math.abs(delta))}`;
	}
</script>

{#if isOpen}
	<div
		class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 backdrop-blur-sm animate-in fade-in duration-200"
		role="dialog"
		aria-modal="true"
		aria-label="Historical Revisions (.umh-versions)"
		use:focusTrap={{ onClose }}
	>
		<div class="relative w-full max-w-3xl max-h-[88dvh] rounded-2xl border border-edge bg-surface shadow-2xl overflow-hidden flex flex-col">
			<!-- Header -->
			<div class="flex items-center justify-between p-5 border-b border-edge bg-surface-inset shrink-0">
				<div class="flex items-center gap-3 min-w-0">
					<div class="w-10 h-10 rounded-xl bg-amber-500/10 border border-amber-500/25 flex items-center justify-center text-status-warning shrink-0">
						<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 8v4l3 3m6-3a9 9 0 11-18 0 9 9 0 0118 0z" />
						</svg>
					</div>
					<div class="flex flex-col min-w-0">
						<h3 class="text-base font-bold text-ink tracking-tight">Version History &amp; Side-by-Side Comparison</h3>
						<span class="text-xs text-ink-muted font-mono truncate">{path}</span>
					</div>
				</div>

				<button
					type="button"
					onclick={onClose}
					aria-label="Close dialog"
					class="p-1.5 rounded-lg text-ink-muted hover:text-ink hover:bg-surface-elevated transition-colors"
				>
					<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12" />
					</svg>
				</button>
			</div>

			<!-- Body -->
			<div class="p-5 flex flex-col gap-5 overflow-y-auto">
				{#if isLoading}
					<div class="py-12 flex flex-col items-center justify-center gap-2 text-ink-muted">
						<div class="w-7 h-7 rounded-full border-2 border-status-warning border-t-transparent animate-spin"></div>
						<span class="text-xs">Comparing live metadata &amp; .umh-versions snapshots...</span>
					</div>
				{:else if error}
					<div class="p-3.5 rounded-xl border border-red-500/35 bg-red-500/10 text-xs text-red-700 dark:text-red-300">
						{error}
					</div>
				{:else}
					<!-- Side-by-Side Metadata Diff Panel -->
					{#if liveMetadata && selectedVersion}
						<div class="flex flex-col gap-3 p-4 rounded-xl bg-surface-inset border border-edge">
							<div class="flex flex-wrap items-center justify-between gap-2 text-xs">
								<span class="font-bold uppercase tracking-wider text-ink">Side-by-Side Revision Comparison</span>
								<div class="flex items-center gap-2">
									<Badge variant={sizeDeltaBytes === 0 ? 'neutral' : 'info'} size="sm">
										Delta: {formatDelta(sizeDeltaBytes)}
									</Badge>
									<Badge variant={hashesMatch ? 'success' : 'warning'} size="sm">
										{hashesMatch ? 'Identical BLAKE3 Content' : 'Content Modified'}
									</Badge>
								</div>
							</div>

							<div class="grid grid-cols-1 sm:grid-cols-2 gap-3 text-xs">
								<!-- Active Production Card -->
								<div class="p-3.5 rounded-xl bg-surface border border-emerald-500/35 flex flex-col gap-2">
									<div class="flex items-center justify-between">
										<span class="font-bold text-ink">Active Production File</span>
										<Badge variant="success" size="sm">LIVE</Badge>
									</div>
									<div class="flex justify-between text-ink-muted">
										<span>Modified:</span>
										<span class="text-ink font-medium">{new Date(liveMetadata.modified_epoch_secs * 1000).toLocaleString()}</span>
									</div>
									<div class="flex justify-between text-ink-muted">
										<span>Size:</span>
										<span class="text-ink font-mono">{formatBytes(liveMetadata.size_bytes)} ({liveMetadata.size_bytes} B)</span>
									</div>
									<div class="flex flex-col gap-0.5 pt-1 border-t border-edge">
										<span class="text-[11px] text-ink-muted">BLAKE3 Digest:</span>
										<span class="font-mono text-[10px] text-ink-secondary break-all">
											{liveMetadata.blake3_hex ?? '—'}
										</span>
									</div>
								</div>

								<!-- Selected Historical Revision Card -->
								<div class="p-3.5 rounded-xl bg-surface border border-amber-500/35 flex flex-col gap-2">
									<div class="flex items-center justify-between">
										<span class="font-bold text-ink">Selected Revision</span>
										<Badge variant="warning" size="sm">.umh-versions</Badge>
									</div>
									<div class="flex justify-between text-ink-muted">
										<span>Archived:</span>
										<span class="text-ink font-medium">{new Date(selectedVersion.version_timestamp_ms).toLocaleString()}</span>
									</div>
									<div class="flex justify-between text-ink-muted">
										<span>Size:</span>
										<span class="text-ink font-mono">{formatBytes(selectedVersion.size_bytes)} ({selectedVersion.size_bytes} B)</span>
									</div>
									<div class="flex flex-col gap-0.5 pt-1 border-t border-edge">
										<span class="text-[11px] text-ink-muted">BLAKE3 Digest:</span>
										<span class="font-mono text-[10px] text-ink-secondary break-all">
											{selectedVersion.blake3_hash}
										</span>
									</div>
									<div class="pt-1 flex justify-end">
										<Button
											variant="primary"
											size="sm"
											loading={isRestoring === selectedVersion.version_timestamp_ms}
											onclick={() => selectedVersion && void handleRestore(selectedVersion.version_timestamp_ms)}
										>
											1-Click Restore This Revision
										</Button>
									</div>
								</div>
							</div>
						</div>
					{/if}

					<!-- Revisions List -->
					{#if versions.length === 0}
						<div class="py-10 text-center text-xs text-ink-muted flex flex-col items-center gap-2 rounded-xl border border-dashed border-edge">
							<span>No historical revisions recorded for this file yet.</span>
							<span class="text-[11px]">Revisions are automatically archived when files are overwritten inside versioning-enabled roots.</span>
						</div>
					{:else}
						<div class="flex flex-col gap-2">
							<span class="text-xs font-semibold uppercase tracking-wider text-ink-muted">
								All Archived Snapshots ({versions.length})
							</span>
							{#each versions as ver (ver.version_timestamp_ms)}
								{@const isSelected = selectedVersion?.version_timestamp_ms === ver.version_timestamp_ms}
								<div
									class="p-3.5 rounded-xl border flex flex-col sm:flex-row items-start sm:items-center justify-between gap-3 transition-colors {isSelected ? 'bg-accent/10 border-accent/50' : 'bg-surface-elevated border-edge'}"
								>
									<button
										type="button"
										onclick={() => (selectedTimestampMs = ver.version_timestamp_ms)}
										class="flex flex-col gap-1 min-w-0 text-left flex-1"
									>
										<div class="flex flex-wrap items-center gap-2">
											<span class="text-xs font-bold text-ink">
												{new Date(ver.version_timestamp_ms).toLocaleString()}
											</span>
											<Badge variant="neutral" size="sm">
												{formatBytes(ver.size_bytes)}
											</Badge>
											{#if isSelected}
												<Badge variant="info" size="sm">Comparing</Badge>
											{/if}
										</div>
										<span class="font-mono text-[10px] text-ink-muted truncate max-w-full">
											{ver.archived_filename} • BLAKE3 {ver.blake3_hash.substring(0, 16)}…
										</span>
									</button>

									<Button
										variant="outline"
										size="sm"
										onclick={() => void handleRestore(ver.version_timestamp_ms)}
										loading={isRestoring === ver.version_timestamp_ms}
									>
										Restore
									</Button>
								</div>
							{/each}
						</div>
					{/if}
				{/if}
			</div>

			<div class="flex justify-end px-5 py-3.5 border-t border-edge bg-surface-inset shrink-0">
				<Button variant="ghost" size="sm" onclick={onClose}>Close</Button>
			</div>
		</div>
	</div>
{/if}
