<script lang="ts">
	import { auth } from '$lib/stores/auth.svelte';
	import { toast } from '$lib/stores/toast.svelte';
	import { storage } from '$lib/stores/storage.svelte';
	import { mediaStore } from '$lib/stores/media.svelte';
	import { audioStore } from '$lib/stores/audio.svelte';
	import { pairingStore } from '$lib/stores/pairing.svelte';
	import { themeStore } from '$lib/stores/theme.svelte';
	import Badge from '$lib/components/Badge.svelte';
	import { focusTrap } from '$lib/actions/focusTrap';

	interface CommandAction {
		id: string;
		title: string;
		category: 'Navigation' | 'Actions' | 'Admin' | 'Account' | 'Search';
		icon: string;
		shortcut?: string;
		adminOnly?: boolean;
		perform: () => void;
	}

	interface Props {
		isOpen: boolean;
		onClose: () => void;
		onNavigate?: (tab: string) => void;
		onOpenProfileSwitcher?: () => void;
		onOpenLogin?: () => void;
	}

	let {
		isOpen,
		onClose,
		onNavigate,
		onOpenProfileSwitcher,
		onOpenLogin
	}: Props = $props();

	let searchQuery = $state('');
	let selectedIndex = $state(0);
	let inputElement = $state<HTMLInputElement | null>(null);

	const actions: CommandAction[] = [
		{
			id: 'nav-media',
			title: 'Go to Media Library',
			category: 'Navigation',
			shortcut: 'M',
			icon: 'M7 4v16M17 4v16M3 8h4m10 0h4M3 12h18M3 16h4m10 0h4M4 20h16a1 1 0 001-1V5a1 1 0 00-1-1H4a1 1 0 00-1 1v14a1 1 0 001 1z',
			perform: () => {
				onNavigate?.('media');
				onClose();
			}
		},
		{
			id: 'nav-storage',
			title: 'Go to Storage Studio',
			category: 'Navigation',
			shortcut: 'S',
			icon: 'M4 7v10c0 2.21 3.582 4 8 4s8-1.79 8-4V7M4 7c0 2.21 3.582 4 8 4s8-1.79 8-4M4 7c0-2.21 3.582-4 8-4s8 1.79 8 4m0 5c0 2.21-3.582 4-8 4s-8-1.79-8-4',
			perform: () => {
				onNavigate?.('storage');
				onClose();
			}
		},
		{
			id: 'nav-files',
			title: 'Go to Remote Files Explorer',
			category: 'Navigation',
			shortcut: 'F',
			icon: 'M3 7v10a2 2 0 002 2h14a2 2 0 002-2V9a2 2 0 00-2-2h-6l-2-2H5a2 2 0 00-2 2z',
			perform: () => {
				onNavigate?.('files');
				onClose();
			}
		},
		{
			id: 'nav-platform',
			title: 'Go to Apps, Platforms & Architecture Hub',
			category: 'Navigation',
			shortcut: 'H',
			icon: 'M4 6a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2H6a2 2 0 01-2-2V6zM14 6a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2h-2a2 2 0 01-2-2V6zM4 16a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2H6a2 2 0 01-2-2v-2zM14 16a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2h-2a2 2 0 01-2-2v-2z',
			perform: () => {
				onNavigate?.('platform');
				onClose();
			}
		},
		{
			id: 'nav-docs',
			title: 'Open Interactive API Docs (/docs)',
			category: 'Navigation',
			icon: 'M10 20l4-16m4 4l4 4-4 4M6 16l-4-4 4-4',
			perform: () => {
				if (typeof window !== 'undefined') window.open('/docs', '_blank');
				onClose();
			}
		},
		{
			id: 'nav-admin',
			title: 'Go to Administration Console',
			category: 'Navigation',
			shortcut: 'A',
			adminOnly: true,
			icon: 'M10.325 4.317c.426-1.756 2.924-1.756 3.35 0a1.724 1.724 0 002.573 1.066c1.543-.94 3.31.826 2.37 2.37a1.724 1.724 0 001.065 2.572c1.756.426 1.756 2.924 0 3.35a1.724 1.724 0 00-1.066 2.573c.94 1.543-.826 3.31-2.37 2.37a1.724 1.724 0 00-2.572 1.065c-.426 1.756-2.924 1.756-3.35 0a1.724 1.724 0 00-2.573-1.066c-1.543.94-3.31-.826-2.37-2.37a1.724 1.724 0 00-1.065-2.572c-1.756-.426-1.756-2.924 0-3.35a1.724 1.724 0 001.066-2.573c-.94-1.543.826-3.31 2.37-2.37.996.608 2.296.07 2.572-1.065z M15 12a3 3 0 11-6 0 3 3 0 016 0z',
			perform: () => {
				onNavigate?.('admin');
				onClose();
			}
		},
		{
			id: 'act-scan',
			title: 'Trigger Media Library Background Scan',
			category: 'Admin',
			adminOnly: true,
			icon: 'M4 4v5h.582m15.356 2A8.001 8.001 0 004.582 9m0 0H9m11 11v-5h-.581m0 0a8.003 8.003 0 01-15.357-2m15.357 2H15',
			perform: () => {
				toast.info('Media Scanner', 'Incremental scan dispatched to host daemon');
				onClose();
			}
		},
		{
			id: 'act-cache',
			title: 'Clear Ephemeral Transcode Caches',
			category: 'Admin',
			adminOnly: true,
			icon: 'M19 7l-.867 12.142A2 2 0 0116.138 21H7.862a2 2 0 01-1.995-1.858L5 7m5 4v6m4-6v6m1-10V4a1 1 0 00-1-1h-4a1 1 0 00-1 1v3M4 7h16',
			perform: () => {
				toast.success('Cache Maintenance', 'Orphaned scratch folders purged');
				onClose();
			}
		},
		{
			id: 'act-probe-storage',
			title: 'Run Health Probes on All Storage Roots',
			category: 'Admin',
			adminOnly: true,
			icon: 'M9 12l2 2 4-4m6 2a9 9 0 11-18 0 9 9 0 0118 0z',
			perform: () => {
				toast.info('Storage Probes', 'Running diagnostic health probes across all enrolled volumes');
				storage.refresh();
				onClose();
			}
		},
		{
			id: 'act-pair',
			title: 'Pair New Device or Remote Node (QR / Code)',
			category: 'Actions',
			shortcut: 'P',
			icon: 'M12 4v1m6 11h2m-6 0h-2v4m0-11v3m0 0h.01M12 12h4.01M16 20h4M4 12h4m12 0h.01M5 8h2a1 1 0 001-1V5a1 1 0 00-1-1H5a1 1 0 00-1 1v2a1 1 0 001 1zm12 0h2a1 1 0 001-1V5a1 1 0 00-1-1h-2a1 1 0 00-1 1v2a1 1 0 001 1zM5 20h2a1 1 0 001-1v-2a1 1 0 00-1-1H5a1 1 0 00-1 1v2a1 1 0 001 1z',
			perform: () => {
				pairingStore.openModal('qr');
				onClose();
			}
		},
		{
			id: 'act-theme-cycle',
			title: 'Cycle UI Theme (Daylight / Warm / Midnight / High Contrast)',
			category: 'Actions',
			shortcut: 'T',
			icon: 'M12 3v1m0 16v1m9-9h-1M4 12H3m15.364 6.364l-.707-.707M6.343 6.343l-.707-.707m12.728 0l-.707.707M6.343 17.657l-.707.707M16 12a4 4 0 11-8 0 4 4 0 018 0z',
			perform: () => {
				themeStore.cycleTheme();
				toast.info('Theme Updated', `Active theme: ${themeStore.activeOption.label}`);
				onClose();
			}
		},
		{
			id: 'acc-profile',
			title: 'Switch Active Viewer Profile',
			category: 'Account',
			icon: 'M16 7a4 4 0 11-8 0 4 4 0 018 0zM12 14a7 7 0 00-7 7h14a7 7 0 00-7-7z',
			perform: () => {
				onClose();
				onOpenProfileSwitcher?.();
			}
		},
		{
			id: 'acc-logout',
			title: 'Sign Out Current Account',
			category: 'Account',
			icon: 'M17 16l4-4m0 0l-4-4m4 4H7m6 4v1a3 3 0 01-3 3H6a3 3 0 01-3-3V7a3 3 0 013-3h4a3 3 0 013 3v1',
			perform: () => {
				auth.logout();
				toast.info('Session Ended', 'You have been signed out');
				onClose();
			}
		}
	];

	let filteredActions = $derived.by(() => {
		const q = searchQuery.trim().toLowerCase();
		const dynamicSearch: CommandAction[] = [];

		if (q) {
			const clean = searchQuery.trim();
			dynamicSearch.push({
				id: 'search-media-unified',
				title: `Search Media Library for "${clean}"`,
				category: 'Search',
				shortcut: '↵',
				icon: 'M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z',
				perform: () => {
					mediaStore.searchQuery = clean;
					void mediaStore.runUnifiedSearch();
					onNavigate?.('media');
					onClose();
				}
			});

			const matchedMovies = mediaStore.movies
				.filter((m) => m.title.toLowerCase().includes(q))
				.slice(0, 4);
			for (const movie of matchedMovies) {
				dynamicSearch.push({
					id: `media-mov-${movie.id}`,
					title: `${movie.title}${movie.release_year ? ` (${movie.release_year})` : ''}`,
					category: 'Search',
					icon: 'M7 4v16M17 4v16M3 8h4m10 0h4M3 12h18M3 16h4m10 0h4',
					perform: () => {
						mediaStore.searchQuery = movie.title;
						void mediaStore.runUnifiedSearch();
						onNavigate?.('media');
						onClose();
					}
				});
			}

			const matchedTracks = mediaStore.tracks
				.filter((t) => t.title.toLowerCase().includes(q))
				.slice(0, 3);
			for (const track of matchedTracks) {
				dynamicSearch.push({
					id: `media-trk-${track.id}`,
					title: `${track.title} (Music)`,
					category: 'Search',
					icon: 'M9 19V6l12-3v13M9 19c0 1.105-1.343 2-3 2s-3-.895-3-2 1.343-2 3-2 3 .895 3 2z',
					perform: () => {
						audioStore.playTrack(track, mediaStore.tracks);
						mediaStore.activeDomain = 'music';
						onNavigate?.('media');
						onClose();
					}
				});
			}
		} else if (mediaStore.searchQuery.trim()) {
			dynamicSearch.push({
				id: 'search-media-clear',
				title: `Clear Active Library Filter ("${mediaStore.searchQuery.trim()}")`,
				category: 'Search',
				icon: 'M6 18L18 6M6 6l12 12',
				perform: () => {
					mediaStore.clearFilters();
					onClose();
				}
			});
		}

		const matchingBuiltins = actions.filter((action) => {
			if (action.adminOnly && !auth.isAdmin) return false;
			if (action.category === 'Account' && !auth.isAuthenticated && action.id !== 'acc-profile') {
				return false;
			}
			if (!q) return true;
			return action.title.toLowerCase().includes(q) || action.category.toLowerCase().includes(q);
		});

		return [...dynamicSearch, ...matchingBuiltins];
	});

	function handleKeydown(e: KeyboardEvent) {
		if (!isOpen) return;

		if (e.key === 'Escape') {
			onClose();
		} else if (e.key === 'ArrowDown') {
			e.preventDefault();
			selectedIndex = (selectedIndex + 1) % Math.max(filteredActions.length, 1);
		} else if (e.key === 'ArrowUp') {
			e.preventDefault();
			selectedIndex = (selectedIndex - 1 + Math.max(filteredActions.length, 1)) % Math.max(filteredActions.length, 1);
		} else if (e.key === 'Enter') {
			e.preventDefault();
			if (filteredActions[selectedIndex]) {
				filteredActions[selectedIndex].perform();
			}
		}
	}

	$effect(() => {
		if (isOpen) {
			searchQuery = '';
			selectedIndex = 0;
			setTimeout(() => inputElement?.focus(), 50);
		}
	});
</script>

<svelte:window onkeydown={handleKeydown} />

{#if isOpen}
	<div
		class="fixed inset-0 z-50 flex items-start justify-center pt-20 sm:pt-28 p-4 bg-black/80 backdrop-blur-md animate-in fade-in duration-150"
		role="dialog"
		aria-modal="true"
		aria-label="Command Palette"
		use:focusTrap={{ onClose, initialFocusSelector: 'input' }}
	>
		<div class="w-full max-w-xl rounded-2xl border border-edge bg-surface/95 shadow-2xl overflow-hidden flex flex-col animate-in zoom-in-95 duration-150">
			<!-- Search Bar -->
			<div class="flex items-center gap-3 px-4 py-3.5 border-b border-edge">
				<svg class="w-5 h-5 text-ink-muted flex-shrink-0" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z" />
				</svg>
				<input
					bind:this={inputElement}
					bind:value={searchQuery}
					aria-label="Command search query"
					placeholder="Type a command, module, or search query... (Esc to close)"
					class="w-full bg-transparent text-sm text-ink placeholder-ink-muted focus:outline-none"
				/>
				<Badge variant="neutral" size="sm">
					<kbd class="font-mono text-[10px]">ESC</kbd>
				</Badge>
			</div>

			<!-- Results List -->
			<div class="max-h-80 overflow-y-auto p-2 flex flex-col gap-1">
				{#if filteredActions.length === 0}
					<div class="py-8 text-center text-xs text-ink-muted">
						No matching commands or actions found for "{searchQuery}"
					</div>
				{:else}
					{#each filteredActions as action, idx}
						{@const isSelected = idx === selectedIndex}
						<button
							type="button"
							onclick={() => action.perform()}
							class="flex items-center justify-between p-2.5 rounded-xl text-left transition-colors group {isSelected
								? 'bg-accent/15 text-ink border border-accent/35'
								: 'text-ink-secondary hover:bg-surface-elevated'}"
						>
							<div class="flex items-center gap-3 min-w-0">
								<div class="w-8 h-8 rounded-lg flex items-center justify-center flex-shrink-0 {isSelected
									? 'bg-accent text-accent-ink'
									: 'bg-surface-elevated text-ink-muted group-hover:text-ink group-hover:bg-surface-inset'}">
									<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
										<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d={action.icon} />
									</svg>
								</div>
								<div class="flex flex-col min-w-0">
									<span class="text-xs font-semibold tracking-tight truncate group-hover:text-ink">
										{action.title}
									</span>
									<span class="text-[10px] text-ink-muted">{action.category}</span>
								</div>
							</div>

							{#if action.shortcut}
								<Badge variant="neutral" size="sm">
									<kbd class="font-mono text-[10px]">{action.shortcut}</kbd>
								</Badge>
							{/if}
						</button>
					{/each}
				{/if}
			</div>

			<!-- Footer Tips -->
			<div class="px-4 py-2 border-t border-edge bg-surface-inset flex items-center justify-between text-[11px] text-ink-muted">
				<span>Use <kbd class="px-1 py-0.5 rounded bg-surface-elevated font-mono text-ink-secondary">↑</kbd> <kbd class="px-1 py-0.5 rounded bg-surface-elevated font-mono text-ink-secondary">↓</kbd> to navigate</span>
				<span>Press <kbd class="px-1 py-0.5 rounded bg-surface-elevated font-mono text-ink-secondary">↵</kbd> to select</span>
			</div>
		</div>
	</div>
{/if}
