<script lang="ts">
	import Badge from './Badge.svelte';
	import Button from './Button.svelte';
	import ProfileSwitcher from './auth/ProfileSwitcher.svelte';
	import { auth } from '$lib/stores/auth.svelte';
	import { pairingStore } from '$lib/stores/pairing.svelte';
	import { castStore } from '$lib/stores/casting.svelte';
	import { themeStore, THEME_OPTIONS, type ThemeId } from '$lib/stores/theme.svelte';
	import { wsClient } from '$lib/api/ws';
	import type { WsConnectionStatus } from '$lib/types/events';

	interface Props {
		activeTab?: string;
		nodeRole?: string;
		version?: string;
		onOpenLogin?: () => void;
		onSelectTab?: (tab: string) => void;
		onOpenCommandPalette?: () => void;
	}

	let {
		activeTab = 'media',
		nodeRole = 'Primary Hub',
		version = 'v0.1.0',
		onOpenLogin,
		onSelectTab,
		onOpenCommandPalette
	}: Props = $props();

	let isProfileSwitcherOpen = $state(false);
	let wsStatus = $state<WsConnectionStatus>(wsClient.getStatus());

	$effect(() => {
		themeStore.init();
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

<header class="sticky top-0 z-40 border-b border-edge bg-canvas/85 backdrop-blur-md">
	<div class="max-w-[1600px] mx-auto px-3 sm:px-6 lg:px-8 h-16 flex items-center justify-between gap-2 sm:gap-4">
		<!-- Brand Logo -->
		<div class="flex items-center gap-2 sm:gap-3 min-w-0">
			<a href="/" class="flex items-center gap-2 sm:gap-2.5 group min-w-0">
				<div class="w-9 h-9 shrink-0 rounded-lg bg-gradient-to-tr from-blue-600 to-indigo-500 flex items-center justify-center text-white shadow-md shadow-blue-500/20 group-hover:scale-105 transition-transform">
					<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M14.752 11.168l-3.197-2.132A1 1 0 0010 9.87v4.263a1 1 0 001.555.832l3.197-2.132a1 1 0 000-1.664z" />
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M21 12a9 9 0 11-18 0 9 9 0 0118 0z" />
					</svg>
				</div>
				<div class="flex flex-col min-w-0">
					<span class="text-sm font-bold tracking-tight text-ink flex items-center gap-1.5 whitespace-nowrap">
						<span class="truncate">Universal Media Hub</span>
						<span class="hidden sm:inline-block shrink-0 text-[10px] font-normal text-accent bg-accent/10 px-1.5 py-0.2 rounded border border-accent/25">
							{version}
						</span>
					</span>
					<span class="hidden sm:block text-[11px] text-ink-muted font-medium truncate">{nodeRole}</span>
				</div>
			</a>
		</div>

		<!-- Nav Items (XL+ mirrors sidebar shortcuts cleanly without crowding tablet/zoom widths) -->
		<nav class="hidden xl:flex items-center gap-1 shrink-0">
			{#each navItems as item}
				<a
					href="#{item.id}"
					onclick={() => onSelectTab?.(item.id)}
					class="px-3 py-2 rounded-lg text-xs font-medium whitespace-nowrap shrink-0 transition-colors flex items-center gap-2 {activeTab === item.id
						? 'bg-accent/15 text-accent border border-accent/35'
						: 'text-ink-secondary hover:text-ink hover:bg-surface-elevated'}"
				>
					<svg class="w-4 h-4 shrink-0" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.8" d={item.icon} />
					</svg>
					{item.label}
				</a>
			{/each}
		</nav>

		<!-- Right Controls & User Profile -->
		<div class="flex items-center gap-1.5 sm:gap-2 shrink-0">
			{#if onOpenCommandPalette}
				<button
					type="button"
					onclick={onOpenCommandPalette}
					aria-label="Open Quick Search"
					title="Search or jump (Ctrl+K)"
					class="md:hidden flex items-center justify-center w-9 h-9 rounded-lg border border-edge bg-surface-elevated text-ink-secondary hover:text-ink transition-colors shrink-0"
				>
					<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z" />
					</svg>
				</button>
			{/if}

			<!-- Theme & Contrast Selector -->
			<div class="flex items-center gap-1 rounded-lg border border-edge bg-surface-elevated px-1.5 sm:px-2 py-1 shrink-0" title="Switch UI Theme & Contrast">
				<svg class="w-3.5 h-3.5 text-accent flex-shrink-0" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 3v1m0 16v1m9-9h-1M4 12H3m15.364 6.364l-.707-.707M6.343 6.343l-.707-.707m12.728 0l-.707.707M6.343 17.657l-.707.707M16 12a4 4 0 11-8 0 4 4 0 018 0z" />
				</svg>
				<select
					aria-label="UI Theme"
					value={themeStore.current}
					onchange={(e) => themeStore.setTheme((e.currentTarget.value as ThemeId))}
					class="bg-transparent text-[11px] font-medium text-ink focus:outline-none cursor-pointer pr-0.5 max-w-[74px] sm:max-w-none"
				>
					{#each THEME_OPTIONS as opt}
						<option value={opt.id}>{opt.shortLabel}</option>
					{/each}
				</select>
			</div>

			<!-- Quick Cast Target Picker Trigger -->
			<button
				type="button"
				onclick={() => castStore.openPicker(true)}
				title={castStore.selectedTarget ? `Cast Target: ${castStore.selectedTarget.name}` : 'Cast to TV / Receiver'}
				aria-label="Open Cast Target Picker"
				class="flex items-center gap-1.5 px-2 sm:px-2.5 py-1.5 rounded-lg text-[11px] font-medium whitespace-nowrap shrink-0 transition-colors border {castStore.selectedTarget
					? 'bg-accent/15 text-accent border-accent/40 hover:bg-accent/20'
					: 'text-ink-secondary hover:text-ink bg-surface-elevated hover:bg-surface-inset border-edge'}"
			>
				<svg class="w-3.5 h-3.5 text-accent shrink-0" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M2 16.1A5 5 0 015.9 20M2 12.05A9 9 0 019.95 20M2 8V6a2 2 0 012-2h16a2 2 0 012 2v12a2 2 0 01-2 2h-6" />
				</svg>
				<span class="hidden lg:inline max-w-[110px] truncate">
					{castStore.selectedTarget ? castStore.selectedTarget.name : 'Cast'}
				</span>
			</button>

			<!-- Quick Device Pairing Trigger -->
			<button
				type="button"
				onclick={() => pairingStore.openModal('qr')}
				title="Pair New Device (QR / Code)"
				class="hidden sm:flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg text-[11px] font-medium whitespace-nowrap shrink-0 text-ink-secondary hover:text-ink bg-surface-elevated hover:bg-surface-inset border border-edge transition-colors"
			>
				<svg class="w-3.5 h-3.5 text-accent shrink-0" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 4v1m6 11h2m-6 0h-2v4m0-11v3m0 0h.01M12 12h4.01M16 20h4M4 12h4m12 0h.01M5 8h2a1 1 0 001-1V5a1 1 0 00-1-1H5a1 1 0 00-1 1v2a1 1 0 001 1zm12 0h2a1 1 0 001-1V5a1 1 0 00-1-1h-2a1 1 0 00-1 1v2a1 1 0 001 1zM5 20h2a1 1 0 001-1v-2a1 1 0 00-1-1H5a1 1 0 00-1 1v2a1 1 0 001 1z" />
				</svg>
				<span class="hidden lg:inline">Pair Device</span>
			</button>

			<!-- WebSocket Status Pill -->
			<div class="hidden sm:flex shrink-0 whitespace-nowrap">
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
						<span class="w-1.5 h-1.5 rounded-full bg-ink-muted"></span>
						Offline
					</Badge>
				{/if}
			</div>

			{#if auth.isAuthenticated && auth.activeProfile}
				<!-- Profile Avatar Dropdown Trigger -->
				<button
					type="button"
					onclick={() => (isProfileSwitcherOpen = true)}
					class="flex items-center gap-1.5 sm:gap-2 p-1 sm:pl-2 sm:pr-2.5 rounded-full bg-surface-elevated hover:bg-surface-inset border border-edge transition-colors group shrink-0"
				>
					<div class="w-7 h-7 rounded-full bg-gradient-to-tr from-blue-600 to-indigo-500 flex items-center justify-center text-xs font-bold text-white shadow-sm shrink-0">
						{auth.activeProfile.name.charAt(0).toUpperCase()}
					</div>
					<span class="hidden sm:inline text-xs font-medium text-ink max-w-[90px] truncate">
						{auth.activeProfile.name}
					</span>
					<svg class="hidden sm:block w-3.5 h-3.5 text-ink-muted group-hover:text-ink transition-transform shrink-0" fill="none" stroke="currentColor" viewBox="0 0 24 24">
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
