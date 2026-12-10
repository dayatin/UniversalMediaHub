<script lang="ts">
	import Button from '$lib/components/Button.svelte';
	import Input from '$lib/components/Input.svelte';
	import { focusTrap } from '$lib/actions/focusTrap';
	import { storage } from '$lib/stores/storage.svelte';
	import type { StorageAccessMode, StorageRootStatus, StorageRootView } from '$lib/types/storage';

	interface Props {
		root: StorageRootView | null;
		isOpen: boolean;
		onClose: () => void;
		onSuccess?: () => void;
	}

	let { root, isOpen, onClose, onSuccess }: Props = $props();

	let name = $state('');
	let accessMode = $state<StorageAccessMode>('ReadWrite');
	let status = $state<StorageRootStatus>('Active');
	let quotaGbString = $state('');
	let versioningEnabled = $state(true);
	let isSubmitting = $state(false);
	let errorMessage = $state<string | null>(null);

	$effect(() => {
		if (root) {
			name = root.name;
			accessMode = root.access_mode;
			status = root.status;
			quotaGbString = root.quota_bytes ? String(Math.round(root.quota_bytes / (1024 * 1024 * 1024))) : '';
			versioningEnabled = root.versioning_enabled;
			errorMessage = null;
		}
	});

	async function handleSubmit(e: Event) {
		e.preventDefault();
		if (!root) return;
		if (!name.trim()) {
			errorMessage = 'Name cannot be empty';
			return;
		}

		isSubmitting = true;
		errorMessage = null;

		try {
			const parsedQuota = parseFloat(quotaGbString);
			const quotaBytes = !isNaN(parsedQuota) && parsedQuota > 0 ? Math.round(parsedQuota * 1024 * 1024 * 1024) : null;
			await storage.updateRoot(root.root_id, {
				name: name.trim(),
				access_mode: accessMode,
				status: status,
				quota_bytes: quotaBytes,
				versioning_enabled: versioningEnabled
			});

			onSuccess?.();
			onClose();
		} catch (err: any) {
			errorMessage = err.message || 'Failed to update storage root';
		} finally {
			isSubmitting = false;
		}
	}
</script>

{#if isOpen && root}
	<div
		class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 backdrop-blur-sm animate-in fade-in duration-200"
		role="dialog"
		aria-modal="true"
		aria-label="Edit Storage Root"
		use:focusTrap={{ onClose }}
	>
		<div class="relative w-full max-w-lg rounded-2xl border border-edge bg-surface shadow-2xl overflow-hidden flex flex-col">
			<!-- Modal Header -->
			<div class="flex items-center justify-between p-6 border-b border-edge bg-surface-inset">
				<div class="flex items-center gap-3">
					<div class="w-10 h-10 rounded-xl bg-accent/10 border border-accent/25 flex items-center justify-center text-accent">
						<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M11 5H6a2 2 0 00-2 2v11a2 2 0 002 2h11a2 2 0 002-2v-5m-1.414-9.414a2 2 0 112.828 2.828L11.828 15H9v-2.828l8.586-8.586z" />
						</svg>
					</div>
					<div class="flex flex-col">
						<h3 class="text-base font-bold text-ink tracking-tight">Edit Storage Root</h3>
						<span class="text-xs text-ink-muted font-mono truncate max-w-xs">{root.canonical_host_path}</span>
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

			<!-- Modal Body Form -->
			<form onsubmit={handleSubmit} class="p-4 sm:p-6 flex flex-col gap-5 overflow-y-auto max-h-[75dvh]">
				{#if errorMessage}
					<div class="p-3.5 rounded-xl border border-red-500/35 bg-red-500/10 text-xs text-red-700 dark:text-red-300 flex items-start gap-2.5">
						<svg class="w-4 h-4 text-status-danger flex-shrink-0 mt-0.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 8v4m0 4h.01M21 12a9 9 0 11-18 0 9 9 0 0118 0z" />
						</svg>
						<span class="leading-relaxed">{errorMessage}</span>
					</div>
				{/if}

				<!-- Display Name -->
				<Input
					label="Display Name"
					bind:value={name}
					required={true}
				/>

				<!-- Access Mode & Status Grid -->
				<div class="grid grid-cols-1 sm:grid-cols-2 gap-4">
					<!-- Access Mode -->
					<div class="flex flex-col gap-1.5">
						<label for="edit-access-mode" class="text-xs font-medium text-ink-secondary">
							Access Permission Mode
						</label>
						<select
							id="edit-access-mode"
							bind:value={accessMode}
							class="w-full px-3.5 py-2.5 rounded-xl bg-surface-elevated border border-edge text-xs text-ink focus:outline-none focus:border-accent focus:ring-1 focus:ring-accent"
						>
							<option value="ReadWrite">Read-Write</option>
							<option value="ReadOnly">Read-Only</option>
						</select>
					</div>

					<!-- Lifecycle Status -->
					<div class="flex flex-col gap-1.5">
						<label for="edit-status" class="text-xs font-medium text-ink-secondary">
							Lifecycle Status Override
						</label>
						<select
							id="edit-status"
							bind:value={status}
							class="w-full px-3.5 py-2.5 rounded-xl bg-surface-elevated border border-edge text-xs text-ink focus:outline-none focus:border-accent focus:ring-1 focus:ring-accent"
						>
							<option value="Active">Active / Online</option>
							<option value="Syncing">Syncing / Indexing</option>
							<option value="Degraded">Degraded</option>
							<option value="Suspended">Suspended</option>
							<option value="Offline">Offline</option>
							<option value="ReadOnlyLocked">Hardware Read-Only</option>
							<option value="Revoked">Revoked</option>
						</select>
					</div>
				</div>

				<!-- Quota Cap (Optional) -->
				<div class="flex flex-col gap-1.5">
					<Input
						label="Storage Quota Cap (GB)"
						type="number"
						placeholder="Leave blank for unconstrained disk capacity"
						bind:value={quotaGbString}
					/>
				</div>

				<!-- Versioning Archival Toggle -->
				<div class="p-3.5 rounded-xl border border-edge bg-surface-inset flex items-start justify-between gap-3">
					<div class="flex flex-col gap-0.5">
						<span class="text-xs font-semibold text-ink">Historical Versioning (.umh-versions)</span>
						<span class="text-[11px] text-ink-muted leading-relaxed">
							Retain bounded revisions of overwritten files in .umh-versions.
						</span>
					</div>
					<input
						type="checkbox"
						aria-label="Enable historical versioning (.umh-versions)"
						bind:checked={versioningEnabled}
						class="w-4 h-4 rounded mt-1 text-accent bg-surface-elevated border-edge focus:ring-accent"
					/>
				</div>

				<!-- Form Actions -->
				<div class="flex items-center justify-end gap-3 pt-2 border-t border-edge">
					<Button variant="ghost" onclick={onClose} disabled={isSubmitting}>
						Cancel
					</Button>
					<Button variant="primary" type="submit" loading={isSubmitting}>
						Save Changes
					</Button>
				</div>
			</form>
		</div>
	</div>
{/if}
