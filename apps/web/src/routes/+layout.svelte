<script lang="ts">
	import '../app.css';
	import type { Snippet } from 'svelte';

	interface Props {
		children?: Snippet;
	}

	let { children }: Props = $props();
</script>

<div class="min-h-screen flex flex-col bg-[#090d16] text-gray-100 font-sans">
	{#if children}
		{@render children()}
	{/if}
</div>
