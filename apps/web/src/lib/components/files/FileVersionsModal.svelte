<script lang="ts">
	import Button from '$lib/components/Button.svelte';
	import Badge from '$lib/components/Badge.svelte';
	import { formatBytes } from '$lib/stores/storage.svelte';
	import { filesApi } from '$lib/api/files';
	import { files } from '$lib/stores/files.svelte';
	import { toast } from '$lib/stores/toast.svelte';
	import type { FileVersionRecord } from '$lib/types/files';

	interface Props {
		rootId: string | null;
		path: string | null;
		isOpen: boolean;
		onClose: () => void;
	}

	let { rootId, path, isOpen, onClose }: Props = $props();

	let versions = $state<FileVersionRecord[]>([]);
	let isLoading = $state(false);
	let isRestoring = $state<number | null>(null);
	let error = $state<string | null>(null);

	$effect(() => {
		if (isOpen && rootId && path) {
			loadVersions(rootId, path);
		} else {
			versions = [];
		}
	});

	async function loadVersions(rId: string, p: string) {
		isLoading = true;
		error = null;
		try {
			const res = await filesApi.listVersions(rId, p);
			versions = res;
		} catch (err: any) {
			error = err.message || 'Failed to list historical versions';
		} finally {
			isLoading = false;
		}
	}

	async function handleRestore(timestampMs: number) {
		if (!rootId || !path) return;
		if (confirm('Restore this revision? The current file will be backed up into .umh-versions before restoring.')) {
			isRestoring = timestampMs;
			try {
				await filesApi.restoreVersion({
					root_id: rootId,
					path,
					version_timestamp_ms: timestampMs
				});
				toast.success('Version Restored', 'Historical revision restored successfully');
				await files.refresh();
				onClose();
			} catch (err: any) {
				toast.danger('Restore Failed', err.message || 'Failed to restore version');
			} finally {
				isRestoring = null;
			}
		}
	}
</script>

{#if isOpen}
	<div
		class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 backdrop-blur-sm animate-in fade-in duration-200"
		role="dialog"
		aria-modal="true"
		aria-label="Historical Revisions (.umh-versions)"
	>
		<div class="relative w-full max-w-xl rounded-2xl border border-edge bg-surface shadow-2xl overflow-hidden flex flex-col">
			<!-- Header -->
			<div class="flex items-center justify-between p-6 border-b border-edge bg-surface-inset">
				<div class="flex items-center gap-3">
					<div class="w-10 h-10 rounded-xl bg-amber-500/10 border border-amber-500/25 flex items-center justify-center text-status-warning">
						<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 8v4l3 3m6-3a9 9 0 11-18 0 9 9 0 0118 0z" />
						</svg>
					</div>
					<div class="flex flex-col">
						<h3 class="text-base font-bold text-ink tracking-tight">Historical Revisions</h3>
						<span class="text-xs text-ink-muted">Archived in .umh-versions (AMB-03)</span>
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
			<div class="p-6 flex flex-col gap-4 overflow-y-auto max-h-[70vh]">
				<div class="flex items-center justify-between p-3 rounded-xl bg-surface-inset border border-edge text-xs">
					<span class="text-ink-muted">Target File:</span>
					<span class="font-mono text-ink truncate max-w-sm">{path}</span>
				</div>

				{#if isLoading}
					<div class="py-12 flex flex-col items-center justify-center gap-2 text-ink-muted">
						<div class="w-7 h-7 rounded-full border-2 border-status-warning border-t-transparent animate-spin"></div>
						<span class="text-xs">Scanning .umh-versions repository...</span>
					</div>
				{:else if error}
					<div class="p-3.5 rounded-xl border border-red-500/35 bg-red-500/10 text-xs text-red-700 dark:text-red-300">
						{error}
					</div>
				{:else if versions.length === 0}
					<div class="py-12 text-center text-xs text-ink-muted flex flex-col items-center gap-2">
						<svg class="w-8 h-8 text-ink-muted" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 8v4l3 3m6-3a9 9 0 11-18 0 9 9 0 0118 0z" />
						</svg>
						<span>No historical revisions recorded for this file yet.</span>
						<span class="text-[11px] text-ink-muted">Revisions are automatically captured when files are mutated or overwritten.</span>
					</div>
				{:else}
					<div class="flex flex-col gap-3">
						{#each versions as ver (ver.version_timestamp_ms)}
							<div class="p-4 rounded-xl bg-surface-elevated border border-edge flex flex-col sm:flex-row items-start sm:items-center justify-between gap-3">
								<div class="flex flex-col gap-1 min-w-0">
									<div class="flex items-center gap-2">
										<span class="text-xs font-bold text-ink">
											{new Date(ver.version_timestamp_ms).toLocaleString()}
										</span>
										<Badge variant="neutral" size="sm">
											{formatBytes(ver.size_bytes)}
										</Badge>
									</div>
									<span class="font-mono text-[10px] text-ink-muted truncate">
										BLAKE3: {ver.blake3_hash.substring(0, 16)}...
									</span>
								</div>

								<Button
									variant="outline"
									size="sm"
									onclick={() => handleRestore(ver.version_timestamp_ms)}
									loading={isRestoring === ver.version_timestamp_ms}
								>
									Restore Revision
								</Button>
							</div>
						{/each}
					</div>
				{/if}

				<div class="flex justify-end pt-2 border-t border-edge">
					<Button variant="ghost" onclick={onClose}>
						Close
					</Button>
				</div>
			</div>
		</div>
	</div>
{/if}
