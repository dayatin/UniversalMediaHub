<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		title: string;
		count?: number;
		countLabel?: string;
		viewAllLabel?: string;
		onViewAll?: () => void;
		icon?: Snippet;
		children: Snippet;
	}

	let {
		title,
		count,
		countLabel,
		viewAllLabel = 'Explore All',
		onViewAll,
		icon,
		children
	}: Props = $props();

	let scrollerEl = $state<HTMLDivElement | null>(null);

	function scrollShelf(direction: -1 | 1) {
		if (!scrollerEl) return;
		const delta = Math.max(260, Math.round(scrollerEl.clientWidth * 0.78)) * direction;
		scrollerEl.scrollBy({ left: delta, behavior: 'smooth' });
	}
</script>

<section class="space-y-3 group/shelf">
	<div class="flex items-center justify-between gap-3">
		<div class="flex items-center gap-2 min-w-0">
			{#if icon}
				<span class="text-accent shrink-0">{@render icon()}</span>
			{/if}
			<h2 class="text-base sm:text-lg font-bold text-ink tracking-tight truncate">{title}</h2>
			{#if countLabel}
				<span class="text-xs text-ink-muted whitespace-nowrap shrink-0">({countLabel})</span>
			{:else if count !== undefined}
				<span class="text-xs text-ink-muted whitespace-nowrap shrink-0">({count})</span>
			{/if}
		</div>

		<div class="flex items-center gap-1.5 shrink-0">
			{#if onViewAll}
				<button
					type="button"
					onclick={onViewAll}
					class="text-xs font-semibold text-accent hover:text-accent-hover px-2 py-1 rounded-lg hover:bg-accent/10 transition-colors"
				>
					{viewAllLabel} →
				</button>
			{/if}
			<div class="hidden sm:flex items-center gap-1">
				<button
					type="button"
					onclick={() => scrollShelf(-1)}
					aria-label="Scroll {title} left"
					class="w-7 h-7 rounded-full border border-edge bg-surface-elevated hover:bg-surface hover:border-accent/50 text-ink-secondary hover:text-ink flex items-center justify-center transition-colors"
				>
					<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M15 19l-7-7 7-7" />
					</svg>
				</button>
				<button
					type="button"
					onclick={() => scrollShelf(1)}
					aria-label="Scroll {title} right"
					class="w-7 h-7 rounded-full border border-edge bg-surface-elevated hover:bg-surface hover:border-accent/50 text-ink-secondary hover:text-ink flex items-center justify-center transition-colors"
				>
					<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M9 5l7 7-7 7" />
					</svg>
				</button>
			</div>
		</div>
	</div>

	<div
		bind:this={scrollerEl}
		class="flex gap-3.5 sm:gap-4 overflow-x-auto pb-2 pt-0.5 scroll-smooth snap-x snap-mandatory no-scrollbar"
	>
		{@render children()}
	</div>
</section>
