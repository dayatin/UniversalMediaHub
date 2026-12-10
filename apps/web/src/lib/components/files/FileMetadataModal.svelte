<script lang="ts">
	import Button from '$lib/components/Button.svelte';
	import Badge from '$lib/components/Badge.svelte';
	import { focusTrap } from '$lib/actions/focusTrap';
	import { formatBytes } from '$lib/stores/storage.svelte';
	import { filesApi } from '$lib/api/files';
	import type { FileMetadataResponse } from '$lib/types/files';

	interface Props {
		rootId: string | null;
		path: string | null;
		isOpen: boolean;
		onClose: () => void;
	}

	let { rootId, path, isOpen, onClose }: Props = $props();

	let metadata = $state<FileMetadataResponse | null>(null);
	let isLoading = $state(false);
	let error = $state<string | null>(null);
	let copiedHash = $state(false);

	$effect(() => {
		if (isOpen && rootId && path) {
			isLoading = true;
			error = null;
			copiedHash = false;
			filesApi
				.getFileMetadata(rootId, path)
				.then((res) => {
					metadata = res;
				})
				.catch((err) => {
					error = err.message || 'Failed to inspect file metadata';
				})
				.finally(() => {
					isLoading = false;
				});
		} else {
			metadata = null;
		}
	});

	function copyBlake3() {
		if (metadata?.blake3_hex) {
			navigator.clipboard.writeText(metadata.blake3_hex);
			copiedHash = true;
			setTimeout(() => (copiedHash = false), 2000);
		}
	}
</script>

{#if isOpen}
	<div
		class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 backdrop-blur-sm animate-in fade-in duration-200"
		role="dialog"
		aria-modal="true"
		aria-label="File Metadata & Integrity"
		use:focusTrap={{ onClose }}
	>
		<div class="relative w-full max-w-lg rounded-2xl border border-edge bg-surface shadow-2xl overflow-hidden flex flex-col">
			<!-- Modal Header -->
			<div class="flex items-center justify-between p-6 border-b border-edge bg-surface-inset">
				<div class="flex items-center gap-3">
					<div class="w-10 h-10 rounded-xl bg-accent/10 border border-accent/25 flex items-center justify-center text-accent">
						<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M13 16h-1v-4h-1m1-4h.01M21 12a9 9 0 11-18 0 9 9 0 0118 0z" />
						</svg>
					</div>
					<div class="flex flex-col">
						<h3 class="text-base font-bold text-ink tracking-tight">Metadata & BLAKE3 Integrity</h3>
						<span class="text-xs text-ink-muted">Cryptographic integrity inspection</span>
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

			<!-- Modal Body -->
			<div class="p-6 flex flex-col gap-5">
				{#if isLoading}
					<div class="py-12 flex flex-col items-center justify-center gap-2 text-ink-muted">
						<div class="w-7 h-7 rounded-full border-2 border-accent border-t-transparent animate-spin"></div>
						<span class="text-xs">Computing BLAKE3 hash and reading metadata...</span>
					</div>
				{:else if error}
					<div class="p-3.5 rounded-xl border border-red-500/35 bg-red-500/10 text-xs text-red-700 dark:text-red-300">
						{error}
					</div>
				{:else if metadata}
					<div class="flex flex-col gap-4">
						<!-- Name & Path -->
						<div class="flex flex-col gap-1 p-3.5 rounded-xl bg-surface-inset border border-edge">
							<div class="flex items-center justify-between">
								<span class="text-sm font-bold text-ink truncate">{metadata.name}</span>
								<Badge variant={metadata.file_type === 'directory' ? 'info' : 'neutral'} size="sm">
									{metadata.file_type}
								</Badge>
							</div>
							<span class="text-xs text-ink-muted font-mono truncate">{metadata.path}</span>
						</div>

						<!-- Attributes Grid -->
						<div class="grid grid-cols-2 gap-3 text-xs">
							<div class="p-3 rounded-xl bg-surface-elevated border border-edge flex flex-col gap-1">
								<span class="text-ink-muted">File Size</span>
								<span class="font-semibold text-ink">
									{formatBytes(metadata.size_bytes)} ({metadata.size_bytes.toLocaleString()} bytes)
								</span>
							</div>

							<div class="p-3 rounded-xl bg-surface-elevated border border-edge flex flex-col gap-1">
								<span class="text-ink-muted">MIME Type</span>
								<span class="font-semibold text-ink truncate">
									{metadata.mime_type || 'application/octet-stream'}
								</span>
							</div>

							<div class="p-3 rounded-xl bg-surface-elevated border border-edge flex flex-col gap-1">
								<span class="text-ink-muted">Last Modified</span>
								<span class="font-semibold text-ink">
									{new Date(metadata.modified_epoch_secs * 1000).toLocaleString()}
								</span>
							</div>

							<div class="p-3 rounded-xl bg-surface-elevated border border-edge flex flex-col gap-1">
								<span class="text-ink-muted">Access Mode</span>
								<span class="font-semibold text-ink">
									{metadata.is_readonly ? 'Read-Only Locked' : 'Read-Write'}
								</span>
							</div>
						</div>

						<!-- BLAKE3 Cryptographic Checksum -->
						{#if metadata.blake3_hex}
							<div class="flex flex-col gap-1.5 p-3.5 rounded-xl bg-surface-inset border border-accent/25">
								<div class="flex items-center justify-between">
									<div class="flex items-center gap-1.5 text-xs font-semibold text-accent">
										<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
											<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M9 12l2 2 4-4m5.618-4.016A11.955 11.955 0 0112 2.944a11.955 11.955 0 01-8.618 3.04A12.02 12.02 0 003 9c0 5.591 3.824 10.29 9 11.622 5.176-1.332 9-6.03 9-11.622 0-1.042-.133-2.052-.382-3.016z" />
										</svg>
										<span>BLAKE3 Cryptographic Digest</span>
									</div>
									<button
										type="button"
										onclick={copyBlake3}
										class="text-xs text-accent hover:text-accent-hover transition-colors"
									>
										{copiedHash ? 'Copied!' : 'Copy Hash'}
									</button>
								</div>
								<span class="font-mono text-[11px] text-ink-secondary break-all select-all p-2 rounded bg-surface border border-edge">
									{metadata.blake3_hex}
								</span>
							</div>
						{/if}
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
