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
	import { focusTrap } from '$lib/actions/focusTrap';
	import { auth } from '$lib/stores/auth.svelte';
	import { api } from '$lib/api/client';
	import { systemApi } from '$lib/api/system';
	import { wsClient } from '$lib/api/ws';
	import {
		detectDeploymentMode,
		getPackageVersionTag,
		resolveDisplayVersion,
		type DeploymentModeInfo
	} from '$lib/utils/runtime';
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
	let isSyncBannerDismissed = $state(false);
	let wsStatus = $state<WsConnectionStatus>(wsClient.getStatus());
	let hubVersion = $state<string>(getPackageVersionTag());
	let hubNodeRole = $state<string>('Primary Hub (Hybrid)');
	let deploymentMode = $state<DeploymentModeInfo>(detectDeploymentMode());

	function refreshDeploymentMode() {
		if (typeof window !== 'undefined') {
			deploymentMode = detectDeploymentMode(window.location.origin, api.getBaseUrl());
		}
	}

	$effect(() => {
		auth.init();
		refreshDeploymentMode();
		void api
			.initializeHubConnection()
			.then(async () => {
				refreshDeploymentMode();
				const info = await systemApi.getInfo().catch(() => null);
				if (info) {
					hubVersion = resolveDisplayVersion(info);
					if (info.node_role) {
						hubNodeRole = `Primary Hub (${info.node_role})`;
					}
				}
			})
			.catch(() => {
				refreshDeploymentMode();
			});

		const unsub = wsClient.onStatusChange((s) => {
			wsStatus = s;
			refreshDeploymentMode();
			if (s.state === 'authenticated' || s.state === 'connected') {
				isSyncBannerDismissed = false;
			}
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

<div class="min-h-screen flex flex-col bg-canvas text-ink font-sans selection:bg-accent selection:text-accent-ink pb-[calc(4.25rem+env(safe-area-inset-bottom))] md:pb-0">
	<a
		href="#main-content"
		class="sr-only focus:not-sr-only focus:fixed focus:top-3 focus:left-3 focus:z-[60] focus:px-3.5 focus:py-2 focus:rounded-xl focus:bg-accent focus:text-accent-ink focus:text-xs focus:font-bold focus:shadow-lg"
	>
		Skip to main content
	</a>
	<!-- Top Sticky Application Header -->
	<Header
		{activeTab}
		nodeRole={hubNodeRole}
		version={hubVersion}
		onOpenLogin={() => (isLoginOpen = true)}
		onOpenBootstrap={() => (isBootstrapOpen = true)}
		onSelectTab={handleSelectTab}
		onOpenCommandPalette={() => (isCommandPaletteOpen = true)}
	/>

	<!-- Body Layout (Sidebar + Main Workspace Area) -->
	<div class="flex-1 flex min-w-0 overflow-x-hidden">
		<!-- Sidebar Navigation Rail -->
		<Sidebar
			{activeTab}
			isCollapsed={isSidebarCollapsed}
			onSelectTab={handleSelectTab}
			onToggleCollapse={() => (isSidebarCollapsed = !isSidebarCollapsed)}
			onOpenCommandPalette={() => (isCommandPaletteOpen = true)}
		/>

		<!-- Main Workspace Content -->
		<div class="flex-1 min-w-0 flex flex-col overflow-y-auto overflow-x-hidden">
			{#if auth.isAuthenticated && !isSyncBannerDismissed && (wsStatus.state === 'disconnected' || wsStatus.state === 'revoked')}
				<div class="bg-amber-500/10 border-b border-amber-500/30 px-4 py-2 text-xs flex flex-wrap items-center justify-between gap-2">
					<div class="flex items-center gap-2 text-amber-800 dark:text-amber-200">
						<span class="w-2 h-2 rounded-full shrink-0 {wsStatus.state === 'revoked' ? 'bg-red-500' : 'bg-amber-500'}"></span>
						{#if wsStatus.state === 'revoked'}
							<span>Your session was revoked or expired. Sign in again to restore library access and sync.</span>
						{:else}
							<span>Signed in as <strong>{auth.account?.username ?? 'user'}</strong> — real-time sync connection is paused.</span>
						{/if}
					</div>
					<div class="flex items-center gap-2 shrink-0">
						{#if wsStatus.state === 'revoked'}
							<button
								type="button"
								onclick={() => (isLoginOpen = true)}
								class="px-2.5 py-1 rounded-lg bg-accent text-accent-ink font-semibold hover:bg-accent-hover transition-colors"
							>
								Sign In
							</button>
						{:else}
							<button
								type="button"
								onclick={() => wsClient.connect()}
								class="px-2.5 py-1 rounded-lg bg-amber-500 text-slate-950 font-semibold hover:bg-amber-400 transition-colors"
							>
								Reconnect Sync
							</button>
							<button
								type="button"
								onclick={() => (isSyncBannerDismissed = true)}
								aria-label="Dismiss sync notice"
								class="px-1.5 py-1 text-ink-muted hover:text-ink"
							>
								Dismiss
							</button>
						{/if}
					</div>
				</div>
			{/if}

			<div class="flex-1">
				{#if children}
					{@render children()}
				{/if}
			</div>

			<!-- Universal Status Bar & Footer -->
			<footer class="border-t border-edge bg-surface-inset px-4 py-3 text-xs text-ink-muted flex flex-col sm:flex-row items-center justify-between gap-3">
				<div class="flex flex-wrap items-center gap-3">
					<span class="font-medium text-ink">Universal Media Hub (UMH)</span>
					<span class="text-ink-muted">•</span>
					<span class="text-[11px] text-ink-muted">Node: {hubNodeRole}</span>
					<span class="text-ink-muted">•</span>
					{#if wsStatus.state === 'authenticated' || wsStatus.state === 'connected'}
						<Badge variant="success" size="sm">
							{wsStatus.lastPingLatencyMs !== null
								? `Sync Live (${wsStatus.lastPingLatencyMs}ms)`
								: 'Sync Live'}
						</Badge>
					{:else if wsStatus.state === 'connecting'}
						<Badge variant="warning" size="sm">
							Connecting Sync{wsStatus.reconnectAttempts > 0 ? ` (#${wsStatus.reconnectAttempts})` : '...'}
						</Badge>
					{:else if wsStatus.state === 'revoked'}
						<Badge variant="danger" size="sm">Session Expired</Badge>
					{:else if auth.isAuthenticated}
						<button
							type="button"
							onclick={() => wsClient.connect()}
							class="inline-flex items-center gap-1 rounded-full border border-amber-500/35 bg-amber-500/15 px-2 py-0.5 text-xs font-medium text-amber-800 dark:text-amber-300 hover:bg-amber-500/25 transition-colors"
						>
							Sync Paused · Reconnect
						</button>
					{:else}
						<Badge variant="neutral" size="sm">Guest Session</Badge>
					{/if}
				</div>

				<div class="flex items-center gap-4 text-[11px] text-ink-muted">
					<button
						type="button"
						onclick={() => (isCommandPaletteOpen = true)}
						class="hover:text-accent transition-colors flex items-center gap-1.5"
					>
						<span>Command Palette</span>
						<kbd class="px-1.5 py-0.5 rounded bg-surface-elevated border border-edge text-ink-secondary font-mono text-[10px]">Ctrl+K</kbd>
					</button>
					<span class="text-ink-muted">•</span>
					<span title={deploymentMode.description}>{deploymentMode.label}</span>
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
		<div
			class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 backdrop-blur-sm animate-in fade-in duration-200"
			role="dialog"
			aria-modal="true"
			aria-label="Sign In"
			use:focusTrap={{ onClose: () => (isLoginOpen = false) }}
		>
			<div class="relative w-full max-w-md">
				<button
					type="button"
					onclick={() => (isLoginOpen = false)}
					aria-label="Close login dialog"
					class="absolute top-4 right-4 z-10 p-1.5 rounded-lg text-ink-muted hover:text-ink hover:bg-surface-elevated transition-colors"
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
		<div
			class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 backdrop-blur-sm animate-in fade-in duration-200"
			role="dialog"
			aria-modal="true"
			aria-label="Initial Host Setup"
			use:focusTrap={{ onClose: () => (isBootstrapOpen = false) }}
		>
			<div class="relative w-full max-w-lg">
				<button
					type="button"
					onclick={() => (isBootstrapOpen = false)}
					aria-label="Close setup wizard dialog"
					class="absolute top-4 right-4 z-10 p-1.5 rounded-lg text-ink-muted hover:text-ink hover:bg-surface-elevated transition-colors"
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
