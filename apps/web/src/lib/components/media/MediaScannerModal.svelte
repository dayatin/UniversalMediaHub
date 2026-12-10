<script lang="ts">
	import { mediaStore } from '../../stores/media.svelte';
	import Button from '../Button.svelte';
	import Badge from '../Badge.svelte';
	import { focusTrap } from '$lib/actions/focusTrap';

	interface Props {
		isOpen: boolean;
		onClose: () => void;
	}

	let { isOpen, onClose }: Props = $props();

	let scanPath = $state<string>('');
	let forceRescan = $state<boolean>(false);

	function handleScan() {
		void mediaStore.triggerScan({
			path: scanPath.trim() || undefined,
			force_rescan: forceRescan
		});
	}

	function getPhaseBadgeVariant(phase: string | object): 'info' | 'success' | 'warning' | 'danger' | 'neutral' {
		const str = typeof phase === 'string' ? phase : 'Failed';
		switch (str) {
			case 'Completed':
				return 'success';
			case 'Discovering':
			case 'Probing':
				return 'warning';
			case 'Cancelled':
			case 'Idle':
				return 'neutral';
			default:
				return 'danger';
		}
	}

	function getPhaseLabel(phase: string | object): string {
		if (typeof phase === 'string') return phase;
		if (typeof phase === 'object' && phase !== null && 'Failed' in phase) {
			return `Failed: ${(phase as { Failed: string }).Failed}`;
		}
		return 'Unknown';
	}
</script>

{#if isOpen}
	<div
		class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 backdrop-blur-sm animate-fade-in"
		role="dialog"
		aria-modal="true"
		aria-labelledby="scanner-modal-title"
		use:focusTrap={{ onClose }}
	>
		<div
			class="relative w-full max-w-2xl bg-surface border border-edge rounded-2xl shadow-2xl p-4 sm:p-6 overflow-hidden flex flex-col max-h-[90dvh]"
		>
			<!-- Header -->
			<div class="flex items-center justify-between pb-4 border-b border-edge">
				<div class="flex items-center space-x-3">
					<div class="w-10 h-10 rounded-xl bg-accent/10 border border-accent/25 flex items-center justify-center text-accent">
						<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 4v5h.582m15.356 2A8.001 8.001 0 004.582 9m0 0H9m11 11v-5h-.581m0 0a8.003 8.003 0 01-15.357-2m15.357 2H15" />
						</svg>
					</div>
					<div>
						<h2 id="scanner-modal-title" class="text-lg font-bold text-ink">
							Media Library Scanner
						</h2>
						<p class="text-xs text-ink-muted">
							2-phase bounded discovery and media metadata extraction pipeline
						</p>
					</div>
				</div>
				<button
					type="button"
					class="text-ink-muted hover:text-ink p-1.5 rounded-lg hover:bg-surface-elevated transition-colors"
					onclick={onClose}
					aria-label="Close modal"
				>
					<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12" />
					</svg>
				</button>
			</div>

			<!-- Body -->
			<div class="py-4 space-y-4 overflow-y-auto pr-1">
				<!-- Path configuration & scan options -->
				<div class="bg-surface-inset border border-edge rounded-xl p-4 space-y-3">
					<div>
						<label for="scan-path-input" class="block text-xs font-semibold text-ink-secondary mb-1">
							Specific Target Path (Optional)
						</label>
						<input
							id="scan-path-input"
							type="text"
							bind:value={scanPath}
							placeholder="Leave blank to scan all enrolled storage roots"
							class="w-full px-3 py-2 bg-surface border border-edge rounded-lg text-sm text-ink placeholder-ink-muted focus:outline-none focus:border-accent"
							disabled={mediaStore.isScanning}
						/>
					</div>

					<label class="flex items-center space-x-2 cursor-pointer select-none">
						<input
							type="checkbox"
							bind:checked={forceRescan}
							class="w-4 h-4 rounded bg-surface border-edge text-accent focus:ring-accent"
							disabled={mediaStore.isScanning}
						/>
						<span class="text-xs text-ink-secondary">
							Force Full Rescan (bypass incremental size/timestamp cache)
						</span>
					</label>
				</div>

				<!-- Telemetry & Metrics -->
				{#if mediaStore.scannerProgress}
					<div class="bg-surface-inset border border-edge rounded-xl p-4 space-y-3">
						<div class="flex items-center justify-between">
							<span class="text-xs font-semibold text-ink-muted uppercase tracking-wider">Scanner Telemetry</span>
							<Badge variant={getPhaseBadgeVariant(mediaStore.scannerProgress.phase)}>
								{getPhaseLabel(mediaStore.scannerProgress.phase)}
							</Badge>
						</div>

						<div class="grid grid-cols-2 sm:grid-cols-4 gap-2">
							<div class="p-2.5 rounded-lg bg-surface border border-edge text-center">
								<div class="text-[10px] text-ink-muted uppercase font-medium">Discovered</div>
								<div class="text-base font-bold text-ink mt-0.5">{mediaStore.scannerProgress.total_discovered}</div>
							</div>
							<div class="p-2.5 rounded-lg bg-surface border border-edge text-center">
								<div class="text-[10px] text-ink-muted uppercase font-medium">Probed</div>
								<div class="text-base font-bold text-accent mt-0.5">{mediaStore.scannerProgress.total_probed}</div>
							</div>
							<div class="p-2.5 rounded-lg bg-surface border border-edge text-center">
								<div class="text-[10px] text-ink-muted uppercase font-medium">Skipped (Cache)</div>
								<div class="text-base font-bold text-status-success mt-0.5">{mediaStore.scannerProgress.total_skipped}</div>
							</div>
							<div class="p-2.5 rounded-lg bg-surface border border-edge text-center">
								<div class="text-[10px] text-ink-muted uppercase font-medium">Quarantined</div>
								<div class="text-base font-bold {mediaStore.scannerProgress.total_quarantined > 0 ? 'text-status-danger' : 'text-ink-muted'} mt-0.5">
									{mediaStore.scannerProgress.total_quarantined}
								</div>
							</div>
						</div>

						{#if mediaStore.scannerProgress.current_file}
							<div class="text-xs text-ink-muted truncate bg-surface p-2 rounded border border-edge font-mono">
								<span class="text-accent font-sans font-semibold">Probing:</span> {mediaStore.scannerProgress.current_file}
							</div>
						{/if}

						<!-- Quarantined Items List -->
						{#if mediaStore.scannerProgress.quarantined && mediaStore.scannerProgress.quarantined.length > 0}
							<div class="mt-3">
								<div class="text-xs font-semibold text-status-danger mb-1 flex items-center space-x-1">
									<svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
										<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 9v2m0 4h.01m-6.938 4h13.856c1.54 0 2.502-1.667 1.732-3L13.732 4c-.77-1.333-2.694-1.333-3.464 0L3.34 16c-.77 1.333.192 3 1.732 3z" />
									</svg>
									<span>Poison-File Quarantine Entries</span>
								</div>
								<div class="max-h-32 overflow-y-auto space-y-1.5 pr-1">
									{#each mediaStore.scannerProgress.quarantined as item}
										<div class="p-2 rounded bg-red-500/10 border border-red-500/30 text-[11px] text-red-700 dark:text-red-200">
											<div class="font-mono font-medium truncate">{item.file_path}</div>
											<div class="text-status-danger text-[10px] mt-0.5">{item.error_message}</div>
										</div>
									{/each}
								</div>
							</div>
						{/if}
					</div>
				{/if}
			</div>

			<!-- Footer -->
			<div class="flex items-center justify-end space-x-3 pt-4 border-t border-edge">
				<Button variant="ghost" onclick={onClose}>
					Close
				</Button>
				<Button
					variant="primary"
					disabled={mediaStore.isScanning}
					onclick={handleScan}
				>
					{#if mediaStore.isScanning}
						<svg class="animate-spin -ml-1 mr-2 h-4 w-4 text-current" fill="none" viewBox="0 0 24 24">
							<circle class="opacity-25" cx="12" cy="12" r="10" stroke="currentColor" stroke-width="4"></circle>
							<path class="opacity-75" fill="currentColor" d="M4 12a8 8 0 018-8V0C5.373 0 0 5.373 0 12h4zm2 5.291A7.962 7.962 0 014 12H0c0 3.042 1.135 5.824 3 7.938l3-2.647z"></path>
						</svg>
						Scanning Library...
					{:else}
						Start Library Scan
					{/if}
				</Button>
			</div>
		</div>
	</div>
{/if}
