<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		variant?: 'success' | 'warning' | 'danger' | 'info' | 'neutral';
		size?: 'sm' | 'md';
		class?: string;
		children?: Snippet;
	}

	let { variant = 'neutral', size = 'sm', class: className = '', children }: Props = $props();

	const variantClasses = {
		success: 'bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 border-emerald-500/35',
		warning: 'bg-amber-500/15 text-amber-800 dark:text-amber-300 border-amber-500/35',
		danger: 'bg-red-500/15 text-red-700 dark:text-red-300 border-red-500/35',
		info: 'bg-accent/15 text-accent dark:text-blue-300 border-accent/35',
		neutral: 'bg-surface-elevated text-ink-secondary border-edge'
	};

	const sizeClasses = {
		sm: 'px-2 py-0.5 text-xs',
		md: 'px-2.5 py-1 text-xs'
	};
</script>

<span
	class="inline-flex items-center gap-1 font-medium rounded-full border whitespace-nowrap shrink-0 {sizeClasses[size]} {variantClasses[variant]} {className}"
>
	{#if children}
		{@render children()}
	{/if}
</span>
