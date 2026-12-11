<script lang="ts">
	import Shell from '$lib/components/Shell.svelte';
	import StorageStudio from '$lib/components/storage/StorageStudio.svelte';
	import FileExplorer from '$lib/components/files/FileExplorer.svelte';
	import MediaDashboard from '$lib/components/media/MediaDashboard.svelte';
	import VideoPlayer from '$lib/components/player/VideoPlayer.svelte';
	import AdminConsole from '$lib/components/admin/AdminConsole.svelte';
	import PlatformHub from '$lib/components/platform/PlatformHub.svelte';
	import PairingModal from '$lib/components/pairing/PairingModal.svelte';
	import CastPickerModal from '$lib/components/casting/CastPickerModal.svelte';
	import CastMiniBar from '$lib/components/casting/CastMiniBar.svelte';
	import LoginForm from '$lib/components/auth/LoginForm.svelte';
	import BootstrapWizard from '$lib/components/auth/BootstrapWizard.svelte';
	import { focusTrap } from '$lib/actions/focusTrap';
	import { auth } from '$lib/stores/auth.svelte';
	import { api } from '$lib/api/client';
	import { playerStore } from '$lib/stores/player.svelte';

	// Svelte 5 Runes
	let activeTab = $state('media');

	// Auth Modal States triggered from child views
	let isLoginOpen = $state(false);
	let isBootstrapOpen = $state(false);

	// On mount initialization & two-way URL hash synchronization
	$effect(() => {
		void (async () => {
			await api.initializeHubConnection();
			await auth.init();
		})();

		const validTabs = ['media', 'storage', 'files', 'platform', 'admin'];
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

	// Reflect activeTab changes back into URL hash
	$effect(() => {
		if (typeof window !== 'undefined') {
			const currentHash = window.location.hash.replace(/^#/, '');
			if (currentHash !== activeTab) {
				window.location.hash = activeTab;
			}
		}
	});
</script>

<Shell bind:activeTab>
	<main id="main-content" tabindex="-1" class="max-w-[1600px] w-full mx-auto px-3 sm:px-6 lg:px-8 py-4 sm:py-5 flex flex-col gap-5 focus:outline-none">
		<!-- Module Views Switcher (Starts immediately above the fold) -->
		{#if activeTab === 'media'}
			<MediaDashboard
				onPlayMedia={(mediaId, versionId, title, subtitle) => {
					void playerStore.loadAndPlay(mediaId, versionId, title || 'Media Playback', subtitle || '');
				}}
			/>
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

<!-- Modals triggered from Hero or Showcase -->
{#if isLoginOpen}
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

{#if isBootstrapOpen}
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

<VideoPlayer />
<PairingModal />
<CastPickerModal />
<CastMiniBar />
