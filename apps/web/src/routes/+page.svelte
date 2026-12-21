<script lang="ts">
	import Shell from '$lib/components/Shell.svelte';
	import StorageStudio from '$lib/components/storage/StorageStudio.svelte';
	import FileExplorer from '$lib/components/files/FileExplorer.svelte';
	import MediaDashboard from '$lib/components/media/MediaDashboard.svelte';
	import DeviceMeshDashboard from '$lib/components/mesh/DeviceMeshDashboard.svelte';
	import VideoPlayer from '$lib/components/player/VideoPlayer.svelte';
	import AudioMiniPlayer from '$lib/components/player/AudioMiniPlayer.svelte';
	import AdminConsole from '$lib/components/admin/AdminConsole.svelte';
	import PlatformHub from '$lib/components/platform/PlatformHub.svelte';
	import PairingModal from '$lib/components/pairing/PairingModal.svelte';
	import CastPickerModal from '$lib/components/casting/CastPickerModal.svelte';
	import CastMiniBar from '$lib/components/casting/CastMiniBar.svelte';
	import LoginForm from '$lib/components/auth/LoginForm.svelte';
	import BootstrapWizard from '$lib/components/auth/BootstrapWizard.svelte';
	import HubTrustModal from '$lib/components/auth/HubTrustModal.svelte';
	import Toast from '$lib/components/Toast.svelte';
	import Badge from '$lib/components/Badge.svelte';
	import { focusTrap } from '$lib/actions/focusTrap';
	import { auth } from '$lib/stores/auth.svelte';
	import { api } from '$lib/api/client';
	import { playerStore } from '$lib/stores/player.svelte';
	import { themeStore, THEME_OPTIONS, type ThemeId } from '$lib/stores/theme.svelte';
	import { detectDeploymentMode, getPackageVersionTag } from '$lib/utils/runtime';

	// Svelte 5 Runes
	let activeTab = $state('media');
	let authReady = $state(false);
	let unauthViewMode = $state<'login' | 'bootstrap'>('login');

	// Auth Modal States triggered from child views when authenticated
	let isLoginOpen = $state(false);
	let isBootstrapOpen = $state(false);

	let deploymentMode = $derived(
		typeof window !== 'undefined'
			? detectDeploymentMode(window.location.origin, api.getBaseUrl())
			: detectDeploymentMode()
	);

	// On mount initialization & two-way URL hash synchronization
	$effect(() => {
		themeStore.init();
		void (async () => {
			try {
				await api.initializeHubConnection();
				await auth.init();
				if (auth.bootstrapPending) {
					unauthViewMode = 'bootstrap';
				}
			} finally {
				authReady = true;
			}
		})();

		const validTabs = ['media', 'mesh', 'storage', 'files', 'platform', 'admin'];
		const syncTabFromHash = () => {
			if (typeof window !== 'undefined') {
				const hash = window.location.hash.replace(/^#/, '');
				if (validTabs.includes(hash)) {
					activeTab = hash;
				}
			}
		};

		syncTabFromHash();
		window.addEventListener('hashchange', syncTabFromHash);
		return () => {
			window.removeEventListener('hashchange', syncTabFromHash);
		};
	});

	// Reflect activeTab changes back into URL hash when authenticated
	$effect(() => {
		if (typeof window !== 'undefined' && auth.isAuthenticated) {
			const currentHash = window.location.hash.replace(/^#/, '');
			if (currentHash !== activeTab) {
				window.location.hash = activeTab;
			}
		}
	});
</script>

{#if auth.isAuthenticated}
	<Shell bind:activeTab>
		<main id="main-content" tabindex="-1" class="max-w-[1600px] w-full mx-auto px-3 sm:px-6 lg:px-8 py-4 sm:py-5 flex flex-col gap-5 focus:outline-none">
			<!-- Module Views Switcher (Starts immediately above the fold) -->
			{#if activeTab === 'media'}
				<MediaDashboard
					onPlayMedia={(mediaId, versionId, title, subtitle) => {
						void playerStore.loadAndPlay(mediaId, versionId, title || 'Media Playback', subtitle || '');
					}}
				/>
			{:else if activeTab === 'mesh'}
				<DeviceMeshDashboard onNavigate={(tab) => (activeTab = tab)} />
			{:else if activeTab === 'storage'}
				<StorageStudio
					onOpenLogin={() => (isLoginOpen = true)}
					onOpenBootstrap={() => (isBootstrapOpen = true)}
				/>
			{:else if activeTab === 'files'}
				<FileExplorer />
			{:else if activeTab === 'platform'}
				<PlatformHub
					onNavigate={(tab) => (activeTab = tab)}
					onOpenLogin={() => (isLoginOpen = true)}
					onOpenBootstrap={() => (isBootstrapOpen = true)}
				/>
			{:else if activeTab === 'admin'}
				<AdminConsole
					onOpenLogin={() => (isLoginOpen = true)}
					onOpenBootstrap={() => (isBootstrapOpen = true)}
				/>
			{/if}
		</main>
	</Shell>

	<VideoPlayer />
	<AudioMiniPlayer />
	<PairingModal />
	<CastPickerModal />
	<CastMiniBar />
{:else}
	<!-- Full-Screen Cinema Connect & Sign-In View (Subphase 4.1.1) -->
	<main
		id="main-content"
		tabindex="-1"
		data-testid="unauthenticated-connect-view"
		class="min-h-screen w-full flex flex-col items-center justify-center px-4 py-8 bg-canvas text-ink relative overflow-hidden focus:outline-none"
	>
		<!-- Subtle ambient cinema backdrop -->
		<div class="pointer-events-none fixed inset-0 overflow-hidden" aria-hidden="true">
			<div class="absolute -top-40 left-1/2 -translate-x-1/2 w-[42rem] h-[42rem] rounded-full bg-accent/10 blur-3xl"></div>
		</div>

		<!-- Top Compact Bar: Brand Tag & Theme Selector -->
		<div class="relative z-10 w-full max-w-md flex items-center justify-between mb-5">
			<div class="flex items-center gap-2.5">
				<div class="w-9 h-9 rounded-xl bg-gradient-to-tr from-blue-600 to-indigo-500 flex items-center justify-center text-white shadow-lg shadow-blue-500/20">
					<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M14.752 11.168l-3.197-2.132A1 1 0 0010 9.87v4.263a1 1 0 001.555.832l3.197-2.132a1 1 0 000-1.664z" />
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M21 12a9 9 0 11-18 0 9 9 0 0118 0z" />
					</svg>
				</div>
				<div class="flex flex-col">
					<span class="text-sm font-bold tracking-tight text-ink">Universal Media Hub</span>
					<span class="text-[11px] text-ink-muted">{getPackageVersionTag()} · {deploymentMode.label}</span>
				</div>
			</div>

			<div class="flex items-center gap-1.5 rounded-lg border border-edge bg-surface-elevated px-2 py-1" title="Switch UI Theme">
				<span class="w-2.5 h-2.5 rounded-full border border-white/40" style="background-color: {themeStore.activeOption.swatch}"></span>
				<select
					aria-label="UI Theme"
					value={themeStore.current}
					onchange={(e) => themeStore.setTheme(e.currentTarget.value as ThemeId)}
					class="bg-transparent text-xs font-medium text-ink focus:outline-none cursor-pointer"
				>
					{#each THEME_OPTIONS as opt}
						<option class="bg-surface text-ink" value={opt.id}>{opt.shortLabel}</option>
					{/each}
				</select>
			</div>
		</div>

		<!-- Centered Connect / Sign-In Card -->
		<div class="relative z-10 w-full max-w-md flex flex-col gap-3">
			{#if !authReady}
				<div class="py-12 rounded-2xl border border-edge bg-surface flex flex-col items-center justify-center gap-3 text-ink-muted">
					<div class="w-7 h-7 rounded-full border-2 border-accent border-t-transparent animate-spin"></div>
					<span class="text-xs">Connecting to Universal Media Hub...</span>
				</div>
			{:else if unauthViewMode === 'bootstrap' && auth.bootstrapPending}
				<BootstrapWizard
					onSuccess={() => (unauthViewMode = 'login')}
					onCancel={() => (unauthViewMode = 'login')}
					onSwitchToLogin={() => (unauthViewMode = 'login')}
				/>
			{:else}
				<LoginForm
					onSwitchToBootstrap={() => (unauthViewMode = 'bootstrap')}
				/>
			{/if}

			<div class="flex items-center justify-center gap-2 text-[11px] text-ink-muted pt-1">
				<Badge variant="neutral" size="sm">End-to-End Encrypted</Badge>
				<span>•</span>
				<span>Zero-Knowledge Hub Auth</span>
			</div>
		</div>

		<HubTrustModal />
		<Toast />
	</main>
{/if}

<!-- Modals triggered from Hero or Showcase -->
{#if isLoginOpen && auth.isAuthenticated}
	<div
		class="fixed inset-0 z-50 flex items-center justify-center p-3 sm:p-4 bg-black/80 backdrop-blur-sm animate-in fade-in duration-200 overflow-y-auto"
		role="dialog"
		aria-modal="true"
		aria-label="Sign In"
		use:focusTrap={{ onClose: () => (isLoginOpen = false) }}
	>
		<div class="relative w-full max-w-md max-h-[90dvh] overflow-y-auto rounded-2xl">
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

	{#if isBootstrapOpen && auth.isAuthenticated}
	<div
		class="fixed inset-0 z-50 flex items-center justify-center p-3 sm:p-4 bg-black/80 backdrop-blur-sm animate-in fade-in duration-200 overflow-y-auto"
		role="dialog"
		aria-modal="true"
		aria-label="Initial Host Setup"
		use:focusTrap={{ onClose: () => (isBootstrapOpen = false) }}
	>
		<div class="relative w-full max-w-lg max-h-[90dvh] overflow-y-auto rounded-2xl">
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
