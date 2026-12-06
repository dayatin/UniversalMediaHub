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
	class="rounded-xl border border-edge p-5 transition-all {glass
		? 'bg-surface/90 backdrop-blur-md'
		: 'bg-surface'} {hover
		? 'hover:border-edge-strong hover:shadow-lg hover:-translate-y-0.5'
		: ''} {className}"
>
	{#if children}
		{@render children()}
	{/if}
</div>
