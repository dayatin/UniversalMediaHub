<script lang="ts">
	import { auth } from '$lib/stores/auth.svelte';
	import { pairingStore } from '$lib/stores/pairing.svelte';
	import Badge from './Badge.svelte';

	interface Props {
		activeTab: string;
		isCollapsed?: boolean;
		onSelectTab: (tab: string) => void;
		onToggleCollapse?: () => void;
		onOpenCommandPalette?: () => void;
	}

	let {
		activeTab,
		isCollapsed = false,
		onSelectTab,
		onToggleCollapse,
		onOpenCommandPalette
	}: Props = $props();

	const navItems = [
		{
			id: 'media',
			label: 'Media Library',
			badge: '4K',
			icon: 'M7 4v16M17 4v16M3 8h4m10 0h4M3 12h18M3 16h4m10 0h4M4 20h16a1 1 0 001-1V5a1 1 0 00-1-1H4a1 1 0 00-1 1v14a1 1 0 001 1z'
		},
		{
			id: 'storage',
			label: 'Storage Studio',
			badge: 'VFS',
			icon: 'M4 7v10c0 2.21 3.582 4 8 4s8-1.79 8-4V7M4 7c0 2.21 3.582 4 8 4s8-1.79 8-4M4 7c0-2.21 3.582-4 8-4s8 1.79 8 4m0 5c0 2.21-3.582 4-8 4s-8-1.79-8-4'
		},
		{
			id: 'files',
			label: 'Remote Files',
			icon: 'M3 7v10a2 2 0 002 2h14a2 2 0 002-2V9a2 2 0 00-2-2h-6l-2-2H5a2 2 0 00-2 2z'
		},
		{
			id: 'platform',
			label: 'Apps & Architecture',
			badge: 'ALL',
			icon: 'M4 6a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2H6a2 2 0 01-2-2V6zM14 6a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2h-2a2 2 0 01-2-2V6zM4 16a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2H6a2 2 0 01-2-2v-2zM14 16a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2h-2a2 2 0 01-2-2v-2z'
		},
		{
			id: 'admin',
			label: 'Admin Console',
			icon: 'M10.325 4.317c.426-1.756 2.924-1.756 3.35 0a1.724 1.724 0 002.573 1.066c1.543-.94 3.31.826 2.37 2.37a1.724 1.724 0 001.065 2.572c1.756.426 1.756 2.924 0 3.35a1.724 1.724 0 00-1.066 2.573c.94 1.543-.826 3.31-2.37 2.37a1.724 1.724 0 00-2.572 1.065c-.426 1.756-2.924 1.756-3.35 0a1.724 1.724 0 00-2.573-1.066c-1.543.94-3.31-.826-2.37-2.37a1.724 1.724 0 00-1.065-2.572c-1.756-.426-1.756-2.924 0-3.35a1.724 1.724 0 001.066-2.573c-.94-1.543.826-3.31 2.37-2.37.996.608 2.296.07 2.572-1.065z M15 12a3 3 0 11-6 0 3 3 0 016 0z'
		}
	];
</script>

<!-- Desktop / Tablet Sidebar (Hidden on small mobile) -->
<aside
	class="hidden md:flex flex-col border-r border-edge bg-canvas transition-all duration-200 z-30 select-none {isCollapsed
		? 'w-16'
		: 'w-64'}"
>
	<!-- Search / Command Palette Trigger Button -->
	<div class="p-3 border-b border-edge">
		<button
			type="button"
			onclick={onOpenCommandPalette}
			class="w-full flex items-center justify-between p-2 rounded-xl bg-surface border border-edge hover:border-edge-strong text-ink-muted hover:text-ink transition-colors group"
		>
			<div class="flex items-center gap-2.5 min-w-0">
				<svg class="w-4 h-4 text-ink-muted group-hover:text-accent transition-colors flex-shrink-0" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z" />
				</svg>
				{#if !isCollapsed}
					<span class="text-xs truncate">Search or jump to...</span>
				{/if}
			</div>
			{#if !isCollapsed}
				<Badge variant="neutral" size="sm">
					<kbd class="font-mono text-[10px]">Ctrl+K</kbd>
				</Badge>
			{/if}
		</button>
	</div>

	<!-- Navigation Links -->
	<nav class="flex-1 p-3 flex flex-col gap-1.5 overflow-y-auto">
		{#each navItems as item}
			{@const isActive = activeTab === item.id}
			<button
				type="button"
				onclick={() => onSelectTab(item.id)}
				class="w-full flex items-center gap-3 p-2.5 rounded-xl font-medium text-xs transition-all {isActive
					? 'bg-accent/15 text-accent border border-accent/35 shadow-sm'
					: 'text-ink-muted hover:text-ink hover:bg-surface-elevated'}"
				title={isCollapsed ? item.label : undefined}
			>
				<svg class="w-5 h-5 flex-shrink-0 {isActive ? 'text-accent' : 'text-ink-muted'}" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.8" d={item.icon} />
				</svg>

				{#if !isCollapsed}
					<span class="flex-1 text-left tracking-tight truncate">{item.label}</span>
					{#if item.badge}
						<Badge variant={isActive ? 'info' : 'neutral'} size="sm">
							{item.badge}
						</Badge>
					{:else if item.id === 'admin' && !auth.isAdmin}
						<Badge variant="warning" size="sm">Lock</Badge>
					{/if}
				{/if}
			</button>
		{/each}

		<!-- Quick Ecosystem Actions -->
		<div class="mt-3 pt-3 border-t border-edge flex flex-col gap-1">
			{#if !isCollapsed}
				<span class="px-2.5 pb-1 text-[10px] font-semibold uppercase tracking-wider text-ink-muted">Quick Access</span>
			{/if}
			<button
				type="button"
				onclick={() => pairingStore.openModal('qr')}
				class="w-full flex items-center gap-3 p-2.5 rounded-xl font-medium text-xs text-ink-muted hover:text-ink hover:bg-surface-elevated transition-all"
				title={isCollapsed ? 'Pair Device (QR / Code)' : undefined}
			>
				<svg class="w-5 h-5 flex-shrink-0 text-accent" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.8" d="M12 4v1m6 11h2m-6 0h-2v4m0-11v3m0 0h.01M12 12h4.01M16 20h4M4 12h4m12 0h.01M5 8h2a1 1 0 001-1V5a1 1 0 00-1-1H5a1 1 0 00-1 1v2a1 1 0 001 1zm12 0h2a1 1 0 001-1V5a1 1 0 00-1-1h-2a1 1 0 00-1 1v2a1 1 0 001 1zM5 20h2a1 1 0 001-1v-2a1 1 0 00-1-1H5a1 1 0 00-1 1v2a1 1 0 001 1z" />
				</svg>
				{#if !isCollapsed}
					<span class="flex-1 text-left truncate">Pair Device</span>
					<Badge variant="neutral" size="sm">QR</Badge>
				{/if}
			</button>

			<a
				href="/docs"
				target="_blank"
				rel="noreferrer"
				class="w-full flex items-center gap-3 p-2.5 rounded-xl font-medium text-xs text-ink-muted hover:text-ink hover:bg-surface-elevated transition-all"
				title={isCollapsed ? 'OpenAPI Docs (/docs)' : undefined}
			>
				<svg class="w-5 h-5 flex-shrink-0 text-status-success" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.8" d="M10 20l4-16m4 4l4 4-4 4M6 16l-4-4 4-4" />
				</svg>
				{#if !isCollapsed}
					<span class="flex-1 text-left truncate">API Docs</span>
					<Badge variant="neutral" size="sm">/docs</Badge>
				{/if}
			</a>
		</div>
	</nav>

	<!-- Footer Collapse Toggle -->
	{#if onToggleCollapse}
		<div class="p-3 border-t border-edge flex items-center {isCollapsed ? 'justify-center' : 'justify-between'}">
			{#if !isCollapsed}
				<span class="text-[11px] text-ink-muted font-medium">Collapse Sidebar</span>
			{/if}
			<button
				type="button"
				onclick={onToggleCollapse}
				aria-label={isCollapsed ? 'Expand sidebar' : 'Collapse sidebar'}
				class="p-1.5 rounded-lg text-ink-muted hover:text-ink hover:bg-surface-elevated transition-colors"
			>
				<svg class="w-4 h-4 transition-transform {isCollapsed ? 'rotate-180' : ''}" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M11 19l-7-7 7-7m8 14l-7-7 7-7" />
				</svg>
			</button>
		</div>
	{/if}
</aside>

<!-- Mobile Bottom Navigation Bar (< 768px) -->
<nav class="md:hidden fixed bottom-0 left-0 right-0 z-40 border-t border-edge bg-canvas/95 backdrop-blur-xl min-h-[4rem] pb-[env(safe-area-inset-bottom)] px-1 flex items-center justify-around gap-0.5 select-none">
	{#each navItems as item}
		{@const isActive = activeTab === item.id}
		<button
			type="button"
			onclick={() => onSelectTab(item.id)}
			class="flex-1 min-w-0 min-h-[44px] flex flex-col items-center justify-center gap-0.5 py-1.5 px-1 rounded-lg text-[10px] font-medium transition-colors {isActive
				? 'text-accent bg-accent/10'
				: 'text-ink-muted hover:text-ink'}"
		>
			<svg class="w-5 h-5 shrink-0" fill="none" stroke="currentColor" viewBox="0 0 24 24">
				<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d={item.icon} />
			</svg>
			<span class="truncate max-w-full">{item.label.split(' ')[0]}</span>
		</button>
	{/each}
	<button
		type="button"
		onclick={onOpenCommandPalette}
		aria-label="Open quick search"
		class="flex-1 min-w-0 min-h-[44px] flex flex-col items-center justify-center gap-0.5 py-1.5 px-1 rounded-lg text-[10px] font-medium text-ink-muted hover:text-ink transition-colors"
	>
		<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
			<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z" />
		</svg>
		<span>Search</span>
	</button>
</nav>
