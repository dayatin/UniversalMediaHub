<script lang="ts">
	import type { Snippet } from 'svelte';
	import Header from './Header.svelte';
	import Sidebar from './Sidebar.svelte';
	import CommandPalette from './CommandPalette.svelte';
	import Toast from './Toast.svelte';
	import Badge from './Badge.svelte';
	import LoginForm from './auth/LoginForm.svelte';
	import BootstrapWizard from './auth/BootstrapWizard.svelte';
	import ProfileSwitcher from './auth/ProfileSwitcher.svelte';
	import { auth } from '$lib/stores/auth.svelte';
	import { wsClient } from '$lib/api/ws';
	import type { WsConnectionStatus } from '$lib/types/events';

	interface Props {
		activeTab?: string;
		onTabChange?: (tab: string) => void;
		children?: Snippet;
	}

	let {
		activeTab = $bindable('media'),
		onTabChange,
		children
	}: Props = $props();

	let isSidebarCollapsed = $state(false);
	let isCommandPaletteOpen = $state(false);
	let isLoginOpen = $state(false);
	let isBootstrapOpen = $state(false);
	let isProfileSwitcherOpen = $state(false);
	let wsStatus = $state<WsConnectionStatus>(wsClient.getStatus());

	$effect(() => {
		auth.init();
		const unsub = wsClient.onStatusChange((s) => {
			wsStatus = s;
		});
		return unsub;
	});

	function handleGlobalKeydown(e: KeyboardEvent) {
		if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
			e.preventDefault();
			isCommandPaletteOpen = !isCommandPaletteOpen;
		}
	}

	function handleSelectTab(tab: string) {
		activeTab = tab;
		onTabChange?.(tab);
	}
</script>

<svelte:window onkeydown={handleGlobalKeydown} />

<div class="min-h-screen flex flex-col bg-[#090d16] text-gray-100 font-sans selection:bg-blue-600 selection:text-white pb-16 md:pb-0">
	<!-- Top Sticky Application Header -->
	<Header
		{activeTab}
		nodeRole="Primary Hub (Hybrid)"
		version="v0.1.0"
		onOpenLogin={() => (isLoginOpen = true)}
		onSelectTab={handleSelectTab}
	/>

	<!-- Body Layout (Sidebar + Main Workspace Area) -->
	<div class="flex-1 flex overflow-hidden">
		<!-- Sidebar Navigation Rail -->
		<Sidebar
			{activeTab}
			isCollapsed={isSidebarCollapsed}
			onSelectTab={handleSelectTab}
			onToggleCollapse={() => (isSidebarCollapsed = !isSidebarCollapsed)}
			onOpenCommandPalette={() => (isCommandPaletteOpen = true)}
		/>

		<!-- Main Workspace Content -->
		<div class="flex-1 flex flex-col overflow-y-auto">
			<div class="flex-1">
				{#if children}
					{@render children()}
				{/if}
			</div>

			<!-- Universal Status Bar & Footer -->
			<footer class="border-t border-gray-800/80 bg-[#070a10] px-4 py-3 text-xs text-gray-400 flex flex-col sm:flex-row items-center justify-between gap-3">
				<div class="flex items-center gap-3">
					<span class="font-medium text-gray-300">Universal Media Hub (UMH)</span>
					<span class="text-gray-600">•</span>
					<span class="text-[11px] text-gray-400">Node: Primary Hub</span>
					<span class="text-gray-600">•</span>
					{#if wsStatus.lastPingLatencyMs !== null}
						<Badge variant="success" size="sm">
							WS Latency: {wsStatus.lastPingLatencyMs}ms
						</Badge>
					{:else}
						<Badge variant="neutral" size="sm">
							Connected
						</Badge>
					{/if}
				</div>

				<div class="flex items-center gap-4 text-[11px] text-gray-400">
					<button
						type="button"
						onclick={() => (isCommandPaletteOpen = true)}
						class="hover:text-blue-400 transition-colors flex items-center gap-1.5"
					>
						<span>Command Palette</span>
						<kbd class="px-1.5 py-0.5 rounded bg-gray-800 border border-gray-700 text-gray-300 font-mono text-[10px]">Ctrl+K</kbd>
					</button>
					<span class="text-gray-600">•</span>
					<span>Single-Binary Embedded SPA</span>
				</div>
			</footer>
		</div>
	</div>

	<!-- Command Palette Modal -->
	<CommandPalette
		isOpen={isCommandPaletteOpen}
		onClose={() => (isCommandPaletteOpen = false)}
		onNavigate={handleSelectTab}
		onOpenProfileSwitcher={() => (isProfileSwitcherOpen = true)}
		onOpenLogin={() => (isLoginOpen = true)}
	/>

	<!-- Profile Switcher Modal Dialog -->
	<ProfileSwitcher
		isOpen={isProfileSwitcherOpen}
		onClose={() => (isProfileSwitcherOpen = false)}
	/>

	<!-- Login Modal Dialog -->
	{#if isLoginOpen}
		<div class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 backdrop-blur-sm animate-in fade-in duration-200">
			<div class="relative w-full max-w-md">
				<button
					type="button"
					onclick={() => (isLoginOpen = false)}
					aria-label="Close login dialog"
					class="absolute top-4 right-4 z-10 p-1.5 rounded-lg text-gray-400 hover:text-white hover:bg-gray-800 transition-colors"
				>
					<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12" />
					</svg>
				</button>
				<LoginForm
					onSuccess={() => (isLoginOpen = false)}
					onSwitchToBootstrap={() => {
						isLoginOpen = false;
						isBootstrapOpen = true;
					}}
				/>
			</div>
		</div>
	{/if}

	<!-- Bootstrap Setup Modal Dialog -->
	{#if isBootstrapOpen}
		<div class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 backdrop-blur-sm animate-in fade-in duration-200">
			<div class="relative w-full max-w-lg">
				<button
					type="button"
					onclick={() => (isBootstrapOpen = false)}
					aria-label="Close setup wizard dialog"
					class="absolute top-4 right-4 z-10 p-1.5 rounded-lg text-gray-400 hover:text-white hover:bg-gray-800 transition-colors"
				>
					<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12" />
					</svg>
				</button>
				<BootstrapWizard
					onSuccess={() => (isBootstrapOpen = false)}
					onCancel={() => (isBootstrapOpen = false)}
					onSwitchToLogin={() => {
						isBootstrapOpen = false;
						isLoginOpen = true;
					}}
				/>
			</div>
		</div>
	{/if}

	<!-- Global Toast Notifications Container -->
	<Toast />
</div>
