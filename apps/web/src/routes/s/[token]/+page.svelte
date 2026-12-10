<script lang="ts">
	import { page } from '$app/state';
	import SharePublicView from '$lib/components/files/SharePublicView.svelte';

	let token = $derived(page.params.token ?? '');
</script>

{#if token}
	<SharePublicView {token} />
{/if}
