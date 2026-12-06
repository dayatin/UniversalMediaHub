<script lang="ts">
	import Badge from './Badge.svelte';
	import Button from './Button.svelte';
	import ProfileSwitcher from './auth/ProfileSwitcher.svelte';
	import { auth } from '$lib/stores/auth.svelte';
	import { pairingStore } from '$lib/stores/pairing.svelte';
	import { wsClient } from '$lib/api/ws';
	import type { WsConnectionStatus } from '$lib/types/events';

	interface Props {
		activeTab?: string;
		nodeRole?: string;
		version?: string;
		onOpenLogin?: () => void;
		onSelectTab?: (tab: string) => void;
	}

	let {
		activeTab = 'media',
		nodeRole = 'Primary Hub',
		version = 'v0.1.0',
		onOpenLogin,
		onSelectTab
	}: Props = $props();

	let isProfileSwitcherOpen = $state(false);
	let wsStatus = $state<WsConnectionStatus>(wsClient.getStatus());

	$effect(() => {
		const unsub = wsClient.onStatusChange((s) => {
			wsStatus = s;
		});
		return unsub;
	});

	const navItems = [
		{ id: 'media', label: 'Media Library', icon: 'M7 4v16M17 4v16M3 8h4m10 0h4M3 12h18M3 16h4m10 0h4M4 20h16a1 1 0 001-1V5a1 1 0 00-1-1H4a1 1 0 00-1 1v14a1 1 0 001 1z' },
		{ id: 'storage', label: 'Storage Studio', icon: 'M4 7v10c0 2.21 3.582 4 8 4s8-1.79 8-4V7M4 7c0 2.21 3.582 4 8 4s8-1.79 8-4M4 7c0-2.21 3.582-4 8-4s8 1.79 8 4m0 5c0 2.21-3.582 4-8 4s-8-1.79-8-4' },
		{ id: 'files', label: 'Remote Files', icon: 'M3 7v10a2 2 0 002 2h14a2 2 0 002-2V9a2 2 0 00-2-2h-6l-2-2H5a2 2 0 00-2 2z' },
		{ id: 'platform', label: 'Apps & Hub', icon: 'M4 6a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2H6a2 2 0 01-2-2V6zM14 6a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2h-2a2 2 0 01-2-2V6zM4 16a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2H6a2 2 0 01-2-2v-2zM14 16a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2h-2a2 2 0 01-2-2v-2z' },
		{ id: 'admin', label: 'Admin Console', icon: 'M10.325 4.317c.426-1.756 2.924-1.756 3.35 0a1.724 1.724 0 002.573 1.066c1.543-.94 3.31.826 2.37 2.37a1.724 1.724 0 001.065 2.572c1.756.426 1.756 2.924 0 3.35a1.724 1.724 0 00-1.066 2.573c.94 1.543-.826 3.31-2.37 2.37a1.724 1.724 0 00-2.572 1.065c-.426 1.756-2.924 1.756-3.35 0a1.724 1.724 0 00-2.573-1.066c-1.543.94-3.31-.826-2.37-2.37a1.724 1.724 0 00-1.065-2.572c-1.756-.426-1.756-2.924 0-3.35a1.724 1.724 0 001.066-2.573c-.94-1.543.826-3.31 2.37-2.37.996.608 2.296.07 2.572-1.065z M15 12a3 3 0 11-6 0 3 3 0 016 0z' }
	];
</script>

<header class="sticky top-0 z-40 border-b border-gray-800/80 bg-[#090d16]/80 backdrop-blur-md">
	<div class="max-w-7xl mx-auto px-4 sm:px-6 lg:px-8 h-16 flex items-center justify-between gap-4">
		<!-- Brand Logo -->
		<div class="flex items-center gap-3">
			<a href="/" class="flex items-center gap-2.5 group">
				<div class="w-9 h-9 rounded-lg bg-gradient-to-tr from-blue-600 to-indigo-500 flex items-center justify-center text-white shadow-md shadow-blue-500/20 group-hover:scale-105 transition-transform">
					<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M14.752 11.168l-3.197-2.132A1 1 0 0010 9.87v4.263a1 1 0 001.555.832l3.197-2.132a1 1 0 000-1.664z" />
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M21 12a9 9 0 11-18 0 9 9 0 0118 0z" />
					</svg>
				</div>
				<div class="flex flex-col">
					<span class="text-sm font-bold tracking-tight text-white flex items-center gap-1.5">
						Universal Media Hub
						<span class="text-[10px] font-normal text-blue-400 bg-blue-500/10 px-1.5 py-0.2 rounded border border-blue-500/20">
							{version}
						</span>
					</span>
					<span class="text-[11px] text-gray-400 font-medium">{nodeRole}</span>
				</div>
			</a>
		</div>

		<!-- Nav Items -->
		<nav class="hidden md:flex items-center gap-1">
			{#each navItems as item}
				<a
					href="#{item.id}"
					onclick={() => onSelectTab?.(item.id)}
					class="px-3.5 py-2 rounded-lg text-xs font-medium transition-colors flex items-center gap-2 {activeTab === item.id
						? 'bg-blue-600/15 text-blue-400 border border-blue-500/30'
						: 'text-gray-300 hover:text-white hover:bg-gray-800/60'}"
				>
					<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.8" d={item.icon} />
					</svg>
					{item.label}
				</a>
			{/each}
		</nav>

		<!-- Right Controls & User Profile -->
		<div class="flex items-center gap-2.5">
			<!-- Quick Device Pairing Trigger -->
			<button
				type="button"
				onclick={() => pairingStore.openModal('qr')}
				title="Pair New Device (QR / Code)"
				class="hidden sm:flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg text-[11px] font-medium text-gray-300 hover:text-white bg-gray-800/70 hover:bg-gray-700/80 border border-gray-700/80 transition-colors"
			>
				<svg class="w-3.5 h-3.5 text-blue-400" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 4v1m6 11h2m-6 0h-2v4m0-11v3m0 0h.01M12 12h4.01M16 20h4M4 12h4m12 0h.01M5 8h2a1 1 0 001-1V5a1 1 0 00-1-1H5a1 1 0 00-1 1v2a1 1 0 001 1zm12 0h2a1 1 0 001-1V5a1 1 0 00-1-1h-2a1 1 0 00-1 1v2a1 1 0 001 1zM5 20h2a1 1 0 001-1v-2a1 1 0 00-1-1H5a1 1 0 00-1 1v2a1 1 0 001 1z" />
				</svg>
				Pair Device
			</button>

			<!-- WebSocket Status Pill -->
			{#if wsStatus.state === 'authenticated' || wsStatus.state === 'connected'}
				<Badge variant="success">
					<span class="w-1.5 h-1.5 rounded-full bg-emerald-400 animate-pulse"></span>
					{wsStatus.state === 'authenticated' ? 'Sync Active' : 'Connected'}
				</Badge>
			{:else if wsStatus.state === 'connecting'}
				<Badge variant="warning">
					<span class="w-1.5 h-1.5 rounded-full bg-amber-400 animate-ping"></span>
					Connecting...
				</Badge>
			{:else}
				<Badge variant="neutral">
					<span class="w-1.5 h-1.5 rounded-full bg-gray-500"></span>
					Offline
				</Badge>
			{/if}

			{#if auth.isAuthenticated && auth.activeProfile}
				<!-- Profile Avatar Dropdown Trigger -->
				<button
					type="button"
					onclick={() => (isProfileSwitcherOpen = true)}
					class="flex items-center gap-2 p-1 pl-2 pr-2.5 rounded-full bg-gray-800/80 hover:bg-gray-700/80 border border-gray-700 transition-colors group"
				>
					<div class="w-7 h-7 rounded-full bg-gradient-to-tr from-blue-600 to-indigo-500 flex items-center justify-center text-xs font-bold text-white shadow-sm">
						{auth.activeProfile.name.charAt(0).toUpperCase()}
					</div>
					<span class="text-xs font-medium text-gray-200 group-hover:text-white max-w-[100px] truncate">
						{auth.activeProfile.name}
					</span>
					<svg class="w-3.5 h-3.5 text-gray-400 group-hover:text-white transition-transform" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M19 9l-7 7-7-7" />
					</svg>
				</button>
			{:else}
				<Button variant="primary" size="sm" onclick={onOpenLogin}>
					Sign In
				</Button>
			{/if}
		</div>
	</div>
</header>

<ProfileSwitcher
	isOpen={isProfileSwitcherOpen}
	onClose={() => (isProfileSwitcherOpen = false)}
/>
