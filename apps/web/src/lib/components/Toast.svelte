<script lang="ts">
	import { toast } from '$lib/stores/toast.svelte';

	const variantStyles = {
		info: 'border-accent/35 bg-surface/95 text-accent shadow-lg',
		success: 'border-emerald-500/35 bg-surface/95 text-emerald-700 dark:text-emerald-300 shadow-lg',
		warning: 'border-amber-500/35 bg-surface/95 text-amber-800 dark:text-amber-300 shadow-lg',
		error: 'border-red-500/35 bg-surface/95 text-red-700 dark:text-red-300 shadow-lg'
	};

	const iconPaths = {
		info: 'M13 16h-1v-4h-1m1-4h.01M21 12a9 9 0 11-18 0 9 9 0 0118 0z',
		success: 'M9 12l2 2 4-4m6 2a9 9 0 11-18 0 9 9 0 0118 0z',
		warning: 'M12 9v2m0 4h.01m-6.938 4h13.856c1.54 0 2.502-1.667 1.732-3L13.732 4c-.77-1.333-2.694-1.333-3.464 0L3.34 16c-.77 1.333.192 3 1.732 3z',
		error: 'M10 14l2-2m0 0l2-2m-2 2l-2-2m2 2l2 2m7-2a9 9 0 11-18 0 9 9 0 0118 0z'
	};
</script>

<div
	class="fixed bottom-4 right-4 z-50 flex flex-col gap-2 max-w-sm w-full pointer-events-none p-2"
	aria-live="polite"
	aria-atomic="true"
>
	{#each toast.toasts as item (item.id)}
		<div
			class="pointer-events-auto flex items-start gap-3 p-4 rounded-xl border backdrop-blur-xl shadow-xl transition-all duration-200 animate-in slide-in-from-bottom-5 {variantStyles[item.variant]}"
			role="alert"
		>
			<svg class="w-5 h-5 flex-shrink-0 mt-0.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
				<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d={iconPaths[item.variant]} />
			</svg>
			<div class="flex-1 flex flex-col gap-0.5 min-w-0">
				<h4 class="text-sm font-semibold text-ink tracking-tight leading-tight">{item.title}</h4>
				{#if item.message}
					<p class="text-xs text-ink-muted leading-relaxed break-words">{item.message}</p>
				{/if}
			</div>
			<button
				type="button"
				onclick={() => toast.remove(item.id)}
				aria-label="Dismiss notification"
				class="text-ink-muted hover:text-ink p-1 rounded-lg hover:bg-surface-elevated transition-colors -mr-1 -mt-1"
			>
				<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12" />
				</svg>
			</button>
		</div>
	{/each}
</div>
