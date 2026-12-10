<script lang="ts">
	import { files } from '$lib/stores/files.svelte';
	import { formatBytes } from '$lib/stores/storage.svelte';

	let isDragging = $state(false);

	function handleDragOver(e: DragEvent) {
		if (files.activeDrag || !e.dataTransfer?.types?.includes('Files')) {
			return;
		}
		e.preventDefault();
		isDragging = true;
	}

	function handleDragLeave(e: DragEvent) {
		if (files.activeDrag) {
			return;
		}
		e.preventDefault();
		isDragging = false;
	}

	async function handleDrop(e: DragEvent) {
		if (files.activeDrag || !e.dataTransfer?.files || e.dataTransfer.files.length === 0) {
			isDragging = false;
			return;
		}
		e.preventDefault();
		isDragging = false;

		const fileList = Array.from(e.dataTransfer.files);
		for (const file of fileList) {
			files.uploadFile(file).catch(() => {});
		}
	}
</script>

<div
	ondragover={handleDragOver}
	ondragleave={handleDragLeave}
	ondrop={handleDrop}
	class="relative w-full rounded-2xl transition-colors {isDragging ? 'ring-2 ring-accent bg-accent/5' : ''}"
	role="region"
	aria-label="File Upload Dropzone"
>
	<!-- Drag Overlay -->
	{#if isDragging}
		<div class="absolute inset-0 z-30 flex flex-col items-center justify-center p-6 rounded-2xl bg-surface/95 border-2 border-dashed border-accent backdrop-blur-sm pointer-events-none animate-in fade-in duration-150">
			<div class="w-14 h-14 rounded-2xl bg-accent/10 border border-accent/25 flex items-center justify-center text-accent mb-2">
				<svg class="w-8 h-8" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M7 16a4 4 0 01-.88-7.903A5 5 0 1115.9 6L16 6a5 5 0 011 9.9M15 13l-3-3m0 0l-3 3m3-3v12" />
				</svg>
			</div>
			<span class="text-sm font-bold text-ink">Drop files to stage chunked upload</span>
			<span class="text-xs text-ink-muted">Files will be staged in .umh-staging with BLAKE3 verification</span>
		</div>
	{/if}

	<!-- Active Uploads Progress Dock -->
	{#if files.activeUploads.length > 0}
		<div class="mb-4 flex flex-col gap-2 p-3 rounded-xl border border-edge bg-surface shadow-xl">
			<div class="flex items-center justify-between text-xs font-semibold text-ink-secondary px-1">
				<span>Active Resumable Uploads ({files.activeUploads.length})</span>
				<span class="text-[11px] text-ink-muted">Staging into .umh-staging</span>
			</div>

			<div class="flex flex-col gap-2 max-h-40 overflow-y-auto">
				{#each files.activeUploads as item (item.upload_id)}
					<div class="p-2.5 rounded-lg bg-surface-inset border border-edge flex flex-col gap-1.5 text-xs">
						<div class="flex items-center justify-between gap-2">
							<span class="font-medium text-ink truncate max-w-xs">{item.file_name}</span>
							<div class="flex items-center gap-2 flex-shrink-0">
								<span class="text-[11px] font-mono text-ink-muted">
									{formatBytes(item.uploaded_bytes)} / {formatBytes(item.total_bytes)} ({item.percentage}%)
								</span>
								{#if item.status === 'completed'}
									<span class="text-status-success font-bold text-[11px]">✓</span>
								{:else if item.status === 'failed'}
									<span class="text-status-danger font-bold text-[11px]">✗</span>
								{/if}
								<button
									type="button"
									onclick={() => files.dismissUpload(item.upload_id)}
									aria-label="Dismiss upload"
									class="text-ink-muted hover:text-ink transition-colors"
								>
									✕
								</button>
							</div>
						</div>

						<!-- Progress Bar -->
						<div class="w-full h-1.5 bg-surface-elevated rounded-full overflow-hidden">
							<div
								class="h-full rounded-full transition-all duration-300 {item.status === 'failed' ? 'bg-rose-500' : item.status === 'completed' ? 'bg-emerald-500' : 'bg-accent'}"
								style="width: {item.percentage}%"
							></div>
						</div>
					</div>
				{/each}
			</div>
		</div>
	{/if}
</div>
