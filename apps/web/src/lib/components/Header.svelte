<script lang="ts">
	import Badge from './Badge.svelte';
	import Button from './Button.svelte';
	import ProfileSwitcher from './auth/ProfileSwitcher.svelte';
	import { auth } from '$lib/stores/auth.svelte';
	import { pairingStore } from '$lib/stores/pairing.svelte';
	import { castStore } from '$lib/stores/casting.svelte';
	import { themeStore, THEME_OPTIONS, type ThemeId } from '$lib/stores/theme.svelte';
	import { mediaStore } from '$lib/stores/media.svelte';
	import { wsClient } from '$lib/api/ws';
	import { getPackageVersionTag } from '$lib/utils/runtime';
	import type { WsConnectionStatus } from '$lib/types/events';

	interface Props {
		activeTab?: string;
		nodeRole?: string;
		version?: string;
		onOpenLogin?: () => void;
		onOpenBootstrap?: () => void;
		onSelectTab?: (tab: string) => void;
		onOpenCommandPalette?: () => void;
	}

	let {
		activeTab: _activeTab = 'media',
		nodeRole = 'Primary Hub',
		version = getPackageVersionTag(),
		onOpenLogin,
		onOpenBootstrap,
		onSelectTab: _onSelectTab,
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
</script>

<header class="sticky top-0 z-40 border-b border-edge bg-canvas/90 backdrop-blur-md">
	<div class="max-w-[1600px] mx-auto px-3 sm:px-5 lg:px-8 h-16 flex items-center justify-between gap-2 sm:gap-4">
		<!-- Brand Logo (shrink-0 prevents "U" truncation at zoomed widths) -->
		<div class="flex items-center gap-2 sm:gap-3 shrink-0">
			<a href="/" class="flex items-center gap-2 sm:gap-2.5 group shrink-0">
				<div class="w-9 h-9 shrink-0 rounded-lg bg-gradient-to-tr from-blue-600 to-indigo-500 flex items-center justify-center text-white shadow-md shadow-blue-500/20 group-hover:scale-105 transition-transform">
					<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M14.752 11.168l-3.197-2.132A1 1 0 0010 9.87v4.263a1 1 0 001.555.832l3.197-2.132a1 1 0 000-1.664z" />
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M21 12a9 9 0 11-18 0 9 9 0 0118 0z" />
					</svg>
				</div>
				<div class="flex flex-col shrink-0">
					<span class="text-sm font-bold tracking-tight text-ink flex items-center gap-1.5 whitespace-nowrap">
						<span class="sm:hidden">UMH</span>
						<span class="hidden sm:inline">Universal Media Hub</span>
						<span class="hidden md:inline-block shrink-0 text-[10px] font-normal text-accent bg-accent/10 px-1.5 py-0.5 rounded border border-accent/25 leading-none">
							{version}
						</span>
					</span>
					<span class="hidden lg:block text-[11px] text-ink-muted font-medium whitespace-nowrap">{nodeRole}</span>
				</div>
			</a>
		</div>

		<!-- Center Global Search Trigger (Desktop / Tablet) -->
		{#if onOpenCommandPalette}
			<button
				type="button"
				onclick={onOpenCommandPalette}
				aria-label="Open global search and command palette"
				class="hidden md:flex flex-1 max-w-md items-center justify-between gap-2 px-3 py-1.5 rounded-xl bg-surface-elevated/80 hover:bg-surface-elevated border border-edge hover:border-edge-strong text-xs text-ink-muted hover:text-ink transition-colors min-w-0"
			>
				<span class="flex items-center gap-2 min-w-0">
					<svg class="w-4 h-4 shrink-0 text-ink-muted" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z" />
					</svg>
					<span class="truncate">
						{#if mediaStore.searchQuery.trim()}
							Search: "{mediaStore.searchQuery.trim()}"
						{:else}
							Search media, files, or commands...
						{/if}
					</span>
				</span>
				<kbd class="shrink-0 px-1.5 py-0.5 rounded bg-surface border border-edge text-[10px] font-mono text-ink-secondary">
					Ctrl+K
				</kbd>
			</button>
		{/if}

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

			<!-- Theme & Color Palette Selector -->
			<div class="flex items-center gap-1.5 rounded-lg border border-edge bg-surface-elevated px-2 sm:px-2.5 py-1.5 shrink-0" title="Switch UI Theme & Color Palette">
				<span
					class="w-3 h-3 rounded-full border border-white/40 shadow-sm shrink-0"
					style="background-color: {themeStore.activeOption.swatch}"
				></span>
				<select
					aria-label="UI Theme"
					value={themeStore.current}
					onchange={(e) => themeStore.setTheme((e.currentTarget.value as ThemeId))}
					class="bg-transparent text-xs font-medium text-ink focus:outline-none cursor-pointer pr-1 max-w-[108px] sm:max-w-none"
				>
					{#each THEME_OPTIONS as opt}
						<option class="bg-surface text-ink" value={opt.id}>{opt.shortLabel}</option>
					{/each}
				</select>
			</div>

			<!-- Quick Cast Target Picker Trigger -->
			<button
				type="button"
				onclick={() => castStore.openPicker(true)}
				title={castStore.selectedTarget ? `Cast Target: ${castStore.selectedTarget.name}` : 'Cast to TV / Receiver'}
				aria-label="Open Cast Target Picker"
				class="flex items-center gap-1.5 px-2 sm:px-2.5 py-1.5 rounded-lg text-xs font-medium whitespace-nowrap shrink-0 transition-colors border {castStore.selectedTarget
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

			<!-- Reconciled Live Sync Status Pill (clickable to reconnect when paused) -->
			<div class="hidden sm:flex shrink-0 whitespace-nowrap">
				{#if wsStatus.state === 'authenticated'}
					<Badge variant="success">
						<span class="w-1.5 h-1.5 rounded-full bg-emerald-400 animate-pulse"></span>
						Sync Active
					</Badge>
				{:else if wsStatus.state === 'connected'}
					<Badge variant="success">
						<span class="w-1.5 h-1.5 rounded-full bg-emerald-400"></span>
						Sync Ready
					</Badge>
				{:else if wsStatus.state === 'connecting'}
					<Badge variant="warning">
						<span class="w-1.5 h-1.5 rounded-full bg-amber-400 animate-ping"></span>
						Connecting...
					</Badge>
				{:else if wsStatus.state === 'revoked'}
					<button
						type="button"
						onclick={() => onOpenLogin?.()}
						class="inline-flex items-center gap-1.5 font-medium rounded-full border px-2.5 py-0.5 text-xs bg-red-500/15 text-red-700 dark:text-red-300 border-red-500/35 hover:bg-red-500/25 transition-colors"
						title="Session expired — click to sign in again"
					>
						<span class="w-1.5 h-1.5 rounded-full bg-red-400"></span>
						Session Expired
					</button>
				{:else if auth.isAuthenticated}
					<button
						type="button"
						onclick={() => wsClient.connect()}
						class="inline-flex items-center gap-1.5 font-medium rounded-full border px-2.5 py-0.5 text-xs bg-amber-500/15 text-amber-800 dark:text-amber-300 border-amber-500/35 hover:bg-amber-500/25 transition-colors"
						title="Signed in via HTTP — click to reconnect real-time WebSocket sync"
					>
						<span class="w-1.5 h-1.5 rounded-full bg-amber-400"></span>
						Sync Paused · Reconnect
					</button>
				{:else}
					<Badge variant="neutral">
						<span class="w-1.5 h-1.5 rounded-full bg-ink-muted"></span>
						Guest Mode
					</Badge>
				{/if}
			</div>

			{#if auth.isAuthenticated && auth.activeProfile}
				<!-- Profile Avatar Dropdown Trigger -->
				<button
					type="button"
					onclick={() => (isProfileSwitcherOpen = true)}
					title={`Profile: ${auth.activeProfile.name} (${auth.account?.role ?? 'member'}) — click to switch or sign out`}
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
				<div class="flex items-center gap-1.5 shrink-0">
					{#if auth.bootstrapPending && onOpenBootstrap}
						<Button variant="outline" size="sm" onclick={onOpenBootstrap}>
							Setup Hub
						</Button>
					{/if}
					<Button variant="primary" size="sm" onclick={onOpenLogin}>
						Sign In
					</Button>
				</div>
			{/if}
		</div>
	</div>
</header>

<ProfileSwitcher
	isOpen={isProfileSwitcherOpen}
	onClose={() => (isProfileSwitcherOpen = false)}
/>
