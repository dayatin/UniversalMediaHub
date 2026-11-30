<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		class?: string;
		hover?: boolean;
		glass?: boolean;
		children?: Snippet;
	}

	let { class: className = '', hover = false, glass = true, children }: Props = $props();
</script>

<div
	class="rounded-xl border border-gray-800/80 p-5 transition-all {glass
		? 'bg-gray-900/60 backdrop-blur-md'
		: 'bg-gray-900'} {hover
		? 'hover:border-gray-700 hover:shadow-lg hover:shadow-blue-500/5 hover:-translate-y-0.5'
		: ''} {className}"
>
	{#if children}
		{@render children()}
	{/if}
</div>
