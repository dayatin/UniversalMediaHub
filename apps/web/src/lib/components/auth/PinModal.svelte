<script lang="ts">
	import Button from '$lib/components/Button.svelte';
	import { focusTrap } from '$lib/actions/focusTrap';

	interface Props {
		isOpen: boolean;
		profileName: string;
		error?: string | null;
		loading?: boolean;
		onSuccess: (pin: string) => void;
		onCancel: () => void;
	}

	let {
		isOpen,
		profileName,
		error = null,
		loading = false,
		onSuccess,
		onCancel
	}: Props = $props();

	let pin = $state('');

	function handleDigit(digit: string) {
		if (pin.length < 4 && !loading) {
			pin += digit;
			if (pin.length === 4) {
				onSuccess(pin);
			}
		}
	}

	function handleBackspace() {
		if (pin.length > 0 && !loading) {
			pin = pin.slice(0, -1);
		}
	}

	function handleKeydown(e: KeyboardEvent) {
		if (!isOpen) return;
		if (e.key >= '0' && e.key <= '9') {
			handleDigit(e.key);
		} else if (e.key === 'Backspace') {
			handleBackspace();
		} else if (e.key === 'Escape') {
			onCancel();
		}
	}

	$effect(() => {
		if (isOpen) {
			pin = '';
		}
	});
</script>

<svelte:window onkeydown={handleKeydown} />

{#if isOpen}
	<div
		class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 backdrop-blur-sm animate-in fade-in duration-200"
		role="dialog"
		aria-modal="true"
		aria-label="Enter Profile PIN"
		use:focusTrap={{ onClose: onCancel }}
	>
		<div class="w-full max-w-sm rounded-2xl border border-edge bg-surface p-6 shadow-2xl flex flex-col items-center gap-5">
			<!-- Header -->
			<div class="flex flex-col items-center gap-1.5 text-center">
				<div class="w-12 h-12 rounded-full bg-accent/10 border border-accent/25 flex items-center justify-center text-accent mb-1">
					<svg class="w-6 h-6" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 15v2m-6 4h12a2 2 0 002-2v-6a2 2 0 00-2-2H6a2 2 0 00-2 2v6a2 2 0 002 2zm10-10V7a4 4 0 00-8 0v4h8z" />
					</svg>
				</div>
				<h3 class="text-lg font-bold text-ink">Enter Profile PIN</h3>
				<p class="text-xs text-ink-muted">Profile <span class="text-accent font-semibold">{profileName}</span> is protected with a PIN</p>
			</div>

			<!-- PIN Dots Indicator -->
			<div class="flex items-center gap-3 my-2">
				{#each [0, 1, 2, 3] as i}
					<div
						class="w-4 h-4 rounded-full border transition-all duration-150 {i < pin.length
							? 'bg-accent border-accent scale-110 shadow-sm'
							: 'border-edge bg-surface-elevated'}"
					></div>
				{/each}
			</div>

			{#if error}
				<p class="text-xs text-status-danger font-medium text-center animate-shake">{error}</p>
			{/if}

			<!-- Numeric Keypad -->
			<div class="grid grid-cols-3 gap-2.5 w-full max-w-[240px]">
				{#each ['1', '2', '3', '4', '5', '6', '7', '8', '9'] as digit}
					<button
						type="button"
						onclick={() => handleDigit(digit)}
						disabled={loading}
						class="h-12 rounded-xl bg-surface-elevated hover:bg-surface-inset active:bg-accent active:text-accent-ink text-ink font-semibold text-lg transition-colors border border-edge flex items-center justify-center disabled:opacity-50"
					>
						{digit}
					</button>
				{/each}
				<div class="h-12"></div>
				<button
					type="button"
					onclick={() => handleDigit('0')}
					disabled={loading}
					class="h-12 rounded-xl bg-surface-elevated hover:bg-surface-inset active:bg-accent active:text-accent-ink text-ink font-semibold text-lg transition-colors border border-edge flex items-center justify-center disabled:opacity-50"
				>
					0
				</button>
				<button
					type="button"
					onclick={handleBackspace}
					aria-label="Backspace"
					disabled={loading || pin.length === 0}
					class="h-12 rounded-xl bg-surface-inset hover:bg-surface-elevated text-ink-secondary hover:text-ink transition-colors border border-edge flex items-center justify-center disabled:opacity-30"
				>
					<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 14l2-2m0 0l2-2m-2 2l-2-2m2 2l2 2M3 12l6.414-6.414A2 2 0 0110.828 5H19a2 2 0 012 2v10a2 2 0 01-2 2h-8.172a2 2 0 01-1.414-.586L3 12z" />
					</svg>
				</button>
			</div>

			<!-- Cancel Button -->
			<div class="w-full pt-2">
				<Button variant="ghost" class="w-full" onclick={onCancel} disabled={loading}>
					Cancel
				</Button>
			</div>
		</div>
	</div>
{/if}
