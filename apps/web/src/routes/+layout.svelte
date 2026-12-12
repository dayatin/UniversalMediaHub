<script lang="ts">
	import '../app.css';
	import type { Snippet } from 'svelte';
	import { themeStore } from '$lib/stores/theme.svelte';

	interface Props {
		children?: Snippet;
	}

	let { children }: Props = $props();

	$effect(() => {
		themeStore.init();
	});
</script>

<div class="min-h-screen flex flex-col bg-canvas text-ink font-sans">
	{#if children}
		{@render children()}
	{/if}
</div>
