<script lang="ts">
	import type { StorageRootStatus } from '$lib/types/storage';
	import Badge from '$lib/components/Badge.svelte';

	interface Props {
		status: StorageRootStatus;
		size?: 'sm' | 'md';
	}

	let { status, size = 'sm' }: Props = $props();

	const statusConfigs: Record<
		StorageRootStatus,
		{
			label: string;
			variant: 'success' | 'warning' | 'danger' | 'info' | 'neutral';
			dotClass: string;
			icon: string;
		}
	> = {
		Active: {
			label: 'Active / Online',
			variant: 'success',
			dotClass: 'bg-emerald-400 animate-pulse',
			icon: 'M5 13l4 4L19 7'
		},
		Syncing: {
			label: 'Syncing / Indexing',
			variant: 'warning',
			dotClass: 'bg-amber-400 animate-ping',
			icon: 'M4 4v5h.582m15.356 2A8.001 8.001 0 004.582 9m0 0H9m11 11v-5h-.581m0 0a8.003 8.003 0 01-15.357-2m15.357 2H15'
		},
		Degraded: {
			label: 'Degraded / Warnings',
			variant: 'danger',
			dotClass: 'bg-rose-500',
			icon: 'M12 9v2m0 4h.01m-6.938 4h13.856c1.54 0 2.502-1.667 1.732-3L13.732 4c-.77-1.333-2.694-1.333-3.464 0L3.34 16c-.77 1.333.192 3 1.732 3z'
		},
		Suspended: {
			label: 'Suspended (Background)',
			variant: 'neutral',
			dotClass: 'bg-ink-muted',
			icon: 'M10 9v6m4-6v6m7-3a9 9 0 11-18 0 9 9 0 0118 0z'
		},
		Offline: {
			label: 'Offline / Unplugged',
			variant: 'neutral',
			dotClass: 'bg-ink-muted',
			icon: 'M18.364 18.364A9 9 0 005.636 5.636m12.728 12.728A9 9 0 015.636 5.636m12.728 12.728L5.636 5.636'
		},
		ReadOnlyLocked: {
			label: 'Hardware Read-Only',
			variant: 'info',
			dotClass: 'bg-blue-400',
			icon: 'M12 15v2m-6 4h12a2 2 0 002-2v-6a2 2 0 00-2-2H6a2 2 0 00-2 2v6a2 2 0 002 2zm10-10V7a4 4 0 00-8 0v4h8z'
		},
		Revoked: {
			label: 'Revoked by Admin',
			variant: 'danger',
			dotClass: 'bg-red-600',
			icon: 'M6 18L18 6M6 6l12 12'
		}
	};

	let config = $derived(statusConfigs[status] || statusConfigs.Offline);
</script>

<Badge variant={config.variant} {size}>
	<span class="w-1.5 h-1.5 rounded-full {config.dotClass} flex-shrink-0"></span>
	<span class="truncate">{config.label}</span>
</Badge>
