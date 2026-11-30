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
		success: 'bg-emerald-500/15 text-emerald-400 border-emerald-500/30',
		warning: 'bg-amber-500/15 text-amber-400 border-amber-500/30',
		danger: 'bg-red-500/15 text-red-400 border-red-500/30',
		info: 'bg-blue-500/15 text-blue-400 border-blue-500/30',
		neutral: 'bg-gray-800 text-gray-300 border-gray-700'
	};

	const sizeClasses = {
		sm: 'px-2 py-0.5 text-xs',
		md: 'px-2.5 py-1 text-xs'
	};
</script>

<span
	class="inline-flex items-center gap-1 font-medium rounded-full border {sizeClasses[size]} {variantClasses[variant]} {className}"
>
	{#if children}
		{@render children()}
	{/if}
</span>
