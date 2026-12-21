<script lang="ts">
	import '../app.css';
	import type { Snippet } from 'svelte';
	import { themeStore } from '$lib/stores/theme.svelte';
	import { registerPwaServiceWorker, subscribeConnectivity } from '$lib/utils/pwa';

	interface Props {
		children?: Snippet;
	}

	let { children }: Props = $props();
	let isOnline = $state(true);

	$effect(() => {
		themeStore.init();
		void registerPwaServiceWorker();
		return subscribeConnectivity((online) => {
			isOnline = online;
		});
	});
</script>

<div class="min-h-screen flex flex-col bg-canvas text-ink font-sans">
	{#if !isOnline}
		<div
			role="status"
			aria-live="polite"
			class="w-full bg-amber-500/20 border-b border-amber-500/40 px-4 py-2 text-center text-xs font-medium text-amber-200"
		>
			Offline Mode — Browser has lost network connectivity. Cached app shell remains available; live streams and transfers will resume automatically when back online.
		</div>
	{/if}
	{#if children}
		{@render children()}
	{/if}
</div>
