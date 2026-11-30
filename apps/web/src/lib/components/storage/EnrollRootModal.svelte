<script lang="ts">
	import Button from '$lib/components/Button.svelte';
	import Input from '$lib/components/Input.svelte';
	import Badge from '$lib/components/Badge.svelte';
	import { storage } from '$lib/stores/storage.svelte';
	import type { StorageAccessMode, StorageClass } from '$lib/types/storage';

	interface Props {
		isOpen: boolean;
		onClose: () => void;
		onSuccess?: () => void;
	}

	let { isOpen, onClose, onSuccess }: Props = $props();

	let name = $state('');
	let path = $state('');
	let storageClass = $state<StorageClass>('LocalDisk');
	let accessMode = $state<StorageAccessMode>('ReadWrite');
	let quotaGbString = $state('');
	let versioningEnabled = $state(true);
	let isSubmitting = $state(false);
	let errorMessage = $state<string | null>(null);

	// Client-side forbidden path detection mirroring containment.rs
	let isPathSuspicious = $derived.by(() => {
		const p = path.trim().toLowerCase();
		if (!p) return false;
		const forbidden = [
			'c:\\windows',
			'c:\\program files',
			'c:\\program files (x86)',
			'c:\\winnt',
			'/etc',
			'/usr',
			'/bin',
			'/sbin',
			'/lib',
			'/lib64',
			'/boot',
			'/dev',
			'/proc',
			'/sys',
			'/system',
			'/library',
			'c:\\',
			'/'
		];
		return forbidden.some((f) => p === f || p.startsWith(f + '\\') || p.startsWith(f + '/'));
	});

	async function handleSubmit(e: Event) {
		e.preventDefault();
		if (!name.trim() || !path.trim()) {
			errorMessage = 'Name and directory path are required';
			return;
		}

		isSubmitting = true;
		errorMessage = null;

		try {
			const parsedQuota = parseFloat(quotaGbString);
			const quotaBytes = !isNaN(parsedQuota) && parsedQuota > 0 ? Math.round(parsedQuota * 1024 * 1024 * 1024) : null;
			await storage.enrollRoot({
				name: name.trim(),
				path: path.trim(),
				storage_class: storageClass,
				access_mode: accessMode,
				quota_bytes: quotaBytes,
				versioning_enabled: versioningEnabled
			});

			// Reset form
			name = '';
			path = '';
			quotaGbString = '';
			versioningEnabled = true;
			onSuccess?.();
			onClose();
		} catch (err: any) {
			errorMessage = err.message || 'Failed to enroll storage root';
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
		aria-label="Enroll Storage Root"
	>
		<div class="relative w-full max-w-xl rounded-2xl border border-gray-800 bg-gray-900 shadow-2xl overflow-hidden flex flex-col">
			<!-- Modal Header -->
			<div class="flex items-center justify-between p-6 border-b border-gray-800 bg-gray-950/60">
				<div class="flex items-center gap-3">
					<div class="w-10 h-10 rounded-xl bg-emerald-500/10 border border-emerald-500/20 flex items-center justify-center text-emerald-400">
						<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 4v16m8-8H4" />
						</svg>
					</div>
					<div class="flex flex-col">
						<h3 class="text-base font-bold text-white tracking-tight">Enroll Storage Root</h3>
						<span class="text-xs text-gray-400">Directory containment & VFS volume enrollment (FR-STR-001)</span>
					</div>
				</div>

				<button
					type="button"
					onclick={onClose}
					aria-label="Close dialog"
					class="p-1.5 rounded-lg text-gray-400 hover:text-white hover:bg-gray-800 transition-colors"
				>
					<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12" />
					</svg>
				</button>
			</div>

			<!-- Modal Body Form -->
			<form onsubmit={handleSubmit} class="p-6 flex flex-col gap-5 overflow-y-auto max-h-[75vh]">
				{#if errorMessage}
					<div class="p-3.5 rounded-xl border border-red-500/30 bg-red-500/10 text-xs text-red-300 flex items-start gap-2.5">
						<svg class="w-4 h-4 text-red-400 flex-shrink-0 mt-0.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 8v4m0 4h.01M21 12a9 9 0 11-18 0 9 9 0 0118 0z" />
						</svg>
						<span class="leading-relaxed">{errorMessage}</span>
					</div>
				{/if}

				<!-- Root Name -->
				<Input
					label="Display Name"
					placeholder="e.g. 4TB Movies Vault, Family Archive, USB Backup"
					bind:value={name}
					required={true}
				/>

				<!-- Directory Path -->
				<div class="flex flex-col gap-1.5">
					<Input
						label="Host Directory Path"
						placeholder="e.g. D:\Media\Movies (Windows) or /mnt/storage (Linux)"
						bind:value={path}
						required={true}
					/>
					<div class="flex items-center justify-between text-[11px] text-gray-400 px-1">
						<span>Must be an existing canonical directory with read permissions.</span>
						{#if isPathSuspicious}
							<Badge variant="danger" size="sm">
								Forbidden OS Path Warning
							</Badge>
						{/if}
					</div>
					{#if isPathSuspicious}
						<div class="p-2.5 rounded-lg border border-amber-500/30 bg-amber-500/10 text-[11px] text-amber-300 leading-relaxed">
							Warning: This path resides in operating system root territory. The backend StorageSandbox will reject enrollment to protect system integrity (NFR-SEC-001).
						</div>
					{/if}
				</div>

				<!-- Storage Class & Access Mode Grid -->
				<div class="grid grid-cols-1 sm:grid-cols-2 gap-4">
					<!-- Storage Class -->
					<div class="flex flex-col gap-1.5">
						<label for="storage-class-select" class="text-xs font-medium text-gray-300">
							Storage Tier Classification
						</label>
						<select
							id="storage-class-select"
							bind:value={storageClass}
							class="w-full px-3.5 py-2.5 rounded-xl bg-gray-800/80 border border-gray-700 text-xs text-white focus:outline-none focus:border-blue-500 focus:ring-1 focus:ring-blue-500"
						>
							<option value="LocalDisk">Local Disk (HDD / SATA SSD)</option>
							<option value="FastNvme">Fast NVMe SSD (Scratch / High Speed)</option>
							<option value="RemovableUsb">Removable USB / SD Card</option>
							<option value="NetworkShare">Network Share (SMB / NFS / NAS)</option>
							<option value="OpticalMedia">Optical Media (CD / DVD / Blu-ray)</option>
							<option value="EphemeralScratch">Ephemeral Scratch Storage</option>
						</select>
					</div>

					<!-- Access Mode -->
					<div class="flex flex-col gap-1.5">
						<label for="access-mode-select" class="text-xs font-medium text-gray-300">
							Access Permission Mode
						</label>
						<select
							id="access-mode-select"
							bind:value={accessMode}
							class="w-full px-3.5 py-2.5 rounded-xl bg-gray-800/80 border border-gray-700 text-xs text-white focus:outline-none focus:border-blue-500 focus:ring-1 focus:ring-blue-500"
						>
							<option value="ReadWrite">Read-Write (Mutations Permitted)</option>
							<option value="ReadOnly">Read-Only (Physical Ceiling Lock)</option>
						</select>
					</div>
				</div>

				<!-- Quota Cap (Optional) -->
				<div class="flex flex-col gap-1.5">
					<Input
						label="Storage Quota Cap (Optional GB)"
						type="number"
						placeholder="Leave blank for unconstrained disk capacity"
						bind:value={quotaGbString}
					/>
					<span class="text-[11px] text-gray-400 px-1">
						When set, writes exceeding this quota ceiling will be blocked by VFS quota enforcement.
					</span>
				</div>

				<!-- Versioning Archival Toggle (AMB-03) -->
				<div class="p-3.5 rounded-xl border border-gray-800 bg-gray-950/40 flex items-start justify-between gap-3">
					<div class="flex flex-col gap-0.5">
						<span class="text-xs font-semibold text-white">Historical Versioning (.umh-versions)</span>
						<span class="text-[11px] text-gray-400 leading-relaxed">
							Retain bounded revisions of overwritten or mutated files in .umh-versions for rollback safety (AMB-03).
						</span>
					</div>
					<input
						type="checkbox"
						aria-label="Enable historical versioning (.umh-versions)"
						bind:checked={versioningEnabled}
						class="w-4 h-4 rounded mt-1 text-blue-600 bg-gray-800 border-gray-700 focus:ring-blue-500"
					/>
				</div>

				<!-- Form Actions -->
				<div class="flex items-center justify-end gap-3 pt-2 border-t border-gray-800">
					<Button variant="ghost" onclick={onClose} disabled={isSubmitting}>
						Cancel
					</Button>
					<Button variant="primary" type="submit" loading={isSubmitting}>
						Enroll Root Volume
					</Button>
				</div>
			</form>
		</div>
	</div>
{/if}
