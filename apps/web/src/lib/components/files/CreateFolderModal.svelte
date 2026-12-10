<script lang="ts">
	import Button from '$lib/components/Button.svelte';
	import Input from '$lib/components/Input.svelte';
	import { focusTrap } from '$lib/actions/focusTrap';
	import { files } from '$lib/stores/files.svelte';

	interface Props {
		isOpen: boolean;
		onClose: () => void;
	}

	let { isOpen, onClose }: Props = $props();

	let folderName = $state('');
	let isSubmitting = $state(false);
	let errorMessage = $state<string | null>(null);

	$effect(() => {
		if (isOpen) {
			folderName = '';
			errorMessage = null;
		}
	});

	async function handleSubmit(e: Event) {
		e.preventDefault();
		if (!folderName.trim()) {
			errorMessage = 'Folder name cannot be empty';
			return;
		}

		isSubmitting = true;
		errorMessage = null;

		try {
			await files.createDirectory(folderName.trim());
			onClose();
		} catch (err: any) {
			errorMessage = err.message || 'Failed to create folder';
		} finally {
			isSubmitting = false;
		}
	}
</script>

{#if isOpen}
	<div
		class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 backdrop-blur-sm animate-in fade-in duration-200"
		role="dialog"
		aria-modal="true"
		aria-label="New Folder"
		use:focusTrap={{ onClose }}
	>
		<div class="relative w-full max-w-md rounded-2xl border border-edge bg-surface shadow-2xl overflow-hidden flex flex-col">
			<!-- Header -->
			<div class="flex items-center justify-between p-6 border-b border-edge bg-surface-inset">
				<div class="flex items-center gap-3">
					<div class="w-10 h-10 rounded-xl bg-accent/10 border border-accent/25 flex items-center justify-center text-accent">
						<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M9 13h6m-3-3v6m-9 1V7a2 2 0 012-2h6l2 2h6a2 2 0 012 2v8a2 2 0 01-2 2H5a2 2 0 01-2-2z" />
						</svg>
					</div>
					<div class="flex flex-col">
						<h3 class="text-base font-bold text-ink tracking-tight">Create New Folder</h3>
						<span class="text-xs text-ink-muted font-mono truncate max-w-xs">{files.currentPath}</span>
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
			<form onsubmit={handleSubmit} class="p-6 flex flex-col gap-4">
				{#if errorMessage}
					<div class="p-3 rounded-xl border border-red-500/35 bg-red-500/10 text-xs text-red-700 dark:text-red-300">
						{errorMessage}
					</div>
				{/if}

				<Input
					label="Folder Name"
					placeholder="e.g. Action, 2026 Recordings, Documents"
					bind:value={folderName}
					required={true}
				/>

				<div class="flex items-center justify-end gap-3 pt-2 border-t border-edge">
					<Button variant="ghost" onclick={onClose} disabled={isSubmitting}>
						Cancel
					</Button>
					<Button variant="primary" type="submit" loading={isSubmitting}>
						Create Folder
					</Button>
				</div>
			</form>
		</div>
	</div>
{/if}
