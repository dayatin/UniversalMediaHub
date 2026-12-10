<script lang="ts">
	import Button from '$lib/components/Button.svelte';
	import Input from '$lib/components/Input.svelte';
	import { focusTrap } from '$lib/actions/focusTrap';
	import { files } from '$lib/stores/files.svelte';
	import type { FileItemView } from '$lib/types/files';

	interface Props {
		item: FileItemView | null;
		isOpen: boolean;
		onClose: () => void;
	}

	let { item, isOpen, onClose }: Props = $props();

	let newName = $state('');
	let isSubmitting = $state(false);
	let errorMessage = $state<string | null>(null);

	$effect(() => {
		if (item && isOpen) {
			newName = item.name;
			errorMessage = null;
		}
	});

	async function handleSubmit(e: Event) {
		e.preventDefault();
		if (!item) return;
		if (!newName.trim()) {
			errorMessage = 'Name cannot be empty';
			return;
		}

		isSubmitting = true;
		errorMessage = null;

		try {
			const parentPath = item.path.substring(0, item.path.lastIndexOf('/'));
			const toPath = parentPath ? `${parentPath}/${newName.trim()}` : `/${newName.trim()}`;
			await files.renameEntry(item.path, toPath);
			onClose();
		} catch (err: any) {
			errorMessage = err.message || 'Failed to rename entry';
		} finally {
			isSubmitting = false;
		}
	}
</script>

{#if isOpen && item}
	<div
		class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 backdrop-blur-sm animate-in fade-in duration-200"
		role="dialog"
		aria-modal="true"
		aria-label="Rename Item"
		use:focusTrap={{ onClose }}
	>
		<div class="relative w-full max-w-md rounded-2xl border border-edge bg-surface shadow-2xl overflow-hidden flex flex-col">
			<!-- Header -->
			<div class="flex items-center justify-between p-6 border-b border-edge bg-surface-inset">
				<div class="flex items-center gap-3">
					<div class="w-10 h-10 rounded-xl bg-accent/10 border border-accent/25 flex items-center justify-center text-accent">
						<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M11 5H6a2 2 0 00-2 2v11a2 2 0 002 2h11a2 2 0 002-2v-5m-1.414-9.414a2 2 0 112.828 2.828L11.828 15H9v-2.828l8.586-8.586z" />
						</svg>
					</div>
					<div class="flex flex-col">
						<h3 class="text-base font-bold text-ink tracking-tight">Rename {item.file_type === 'directory' ? 'Folder' : 'File'}</h3>
						<span class="text-xs text-ink-muted font-mono truncate max-w-xs">{item.path}</span>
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
					label="New Name"
					bind:value={newName}
					required={true}
				/>

				<div class="flex items-center justify-end gap-3 pt-2 border-t border-edge">
					<Button variant="ghost" onclick={onClose} disabled={isSubmitting}>
						Cancel
					</Button>
					<Button variant="primary" type="submit" loading={isSubmitting}>
						Rename
					</Button>
				</div>
			</form>
		</div>
	</div>
{/if}
