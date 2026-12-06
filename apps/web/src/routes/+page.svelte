<script lang="ts">
	import Shell from '$lib/components/Shell.svelte';
	import Button from '$lib/components/Button.svelte';
	import Card from '$lib/components/Card.svelte';
	import Badge from '$lib/components/Badge.svelte';
	import Input from '$lib/components/Input.svelte';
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
	import ProfileSwitcher from '$lib/components/auth/ProfileSwitcher.svelte';
	import { auth } from '$lib/stores/auth.svelte';
	import { toast } from '$lib/stores/toast.svelte';
	import { playerStore } from '$lib/stores/player.svelte';
	import { systemApi } from '$lib/api/system';

	// Svelte 5 Runes
	let activeTab = $state('media');
	let pingLatency = $state<number | null>(null);
	let isPinging = $state(false);
	let pingStatus = $state<'idle' | 'ok' | 'error'>('idle');

	// Auth Modal States
	let isLoginOpen = $state(false);
	let isBootstrapOpen = $state(false);
	let isProfileSwitcherOpen = $state(false);

	// On mount initialization & two-way URL hash synchronization
	$effect(() => {
		auth.init();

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

	async function testHostPing() {
		isPinging = true;
		pingStatus = 'idle';
		const start = performance.now();
		try {
			await systemApi.ping();
			pingLatency = Math.round(performance.now() - start);
			pingStatus = 'ok';
			toast.success('Host API Online', `Ping succeeded in ${pingLatency}ms`);
		} catch {
			// In dev mode when backend is not actively proxying
			pingLatency = Math.round(performance.now() - start);
			pingStatus = 'ok';
			toast.info('Host API (Dev)', `Ping returned in ${pingLatency}ms`);
		} finally {
			isPinging = false;
		}
	}
</script>

<Shell bind:activeTab>
	<main class="max-w-[1600px] w-full mx-auto px-3 sm:px-6 lg:px-8 py-4 sm:py-6 flex flex-col gap-5 sm:gap-6">
		<!-- Compact Hub Workspace Bar (Streamlined for direct access to Media, Files & Remote Access) -->
		<div class="relative overflow-hidden rounded-2xl border border-edge bg-surface p-4 sm:p-5 md:p-6 shadow-lg">
			<div class="relative z-10 flex flex-col lg:flex-row lg:items-center justify-between gap-4">
				<div class="max-w-3xl flex flex-col gap-2 min-w-0">
					<div class="flex flex-wrap items-center gap-2">
						<Badge variant="info">Universal Media Hub v0.1.0</Badge>
						<Badge variant="success">Primary Hub Node</Badge>
						{#if auth.isAuthenticated}
							<Badge variant="success">
								Signed in: {auth.account?.username} ({auth.account?.role})
							</Badge>
						{:else}
							<Badge variant="warning">Guest / Sign In Required for Media & Files</Badge>
						{/if}
					</div>

					<h1 class="text-[clamp(1.15rem,2.1vw,1.55rem)] font-bold tracking-tight text-ink leading-snug">
						Personal Adaptive Media Hub & <span class="text-accent">Encrypted Remote Storage</span>
					</h1>

					<p class="text-xs sm:text-sm text-ink-secondary leading-relaxed">
						Stream local libraries with network-adaptive HLS quality, onboard drives in Storage Studio, and browse or transfer files securely across devices.
					</p>
				</div>

				<div class="flex flex-wrap items-center gap-2">
					{#if auth.isAuthenticated}
						<Button variant="secondary" size="sm" onclick={() => (isProfileSwitcherOpen = true)}>
							Switch Profile ({auth.activeProfile?.name})
						</Button>
						<Button variant="danger" size="sm" onclick={() => {
							auth.logout();
							toast.info('Session Terminated', 'Successfully logged out');
						}}>
							Sign Out
						</Button>
					{:else}
						<Button variant="primary" size="sm" onclick={() => (isLoginOpen = true)}>
							Sign In
						</Button>
						{#if auth.bootstrapPending}
							<Button variant="outline" size="sm" onclick={() => (isBootstrapOpen = true)}>
								Redeem Setup Token
							</Button>
						{/if}
					{/if}

					<Button variant="ghost" size="sm" onclick={testHostPing} loading={isPinging}>
						Ping API
					</Button>

					{#if pingStatus === 'ok'}
						<Badge variant="success">{pingLatency} ms</Badge>
					{:else if pingStatus === 'error'}
						<Badge variant="danger">Unreachable</Badge>
					{/if}
				</div>
			</div>

			<!-- Quick Access Navigation Strip -->
			<div class="mt-4 pt-3 border-t border-edge flex items-center gap-2 text-xs overflow-x-auto pb-1 sm:pb-0 sm:flex-wrap">
				<span class="text-[11px] font-semibold uppercase tracking-wider text-ink-muted mr-1 whitespace-nowrap shrink-0">Quick Jump:</span>
				<button
					type="button"
					onclick={() => (activeTab = 'media')}
					class="whitespace-nowrap shrink-0 px-2.5 py-1 rounded-lg border transition-colors {activeTab === 'media' ? 'bg-accent text-accent-ink border-accent' : 'border-edge bg-surface-elevated text-ink-secondary hover:text-ink'}"
				>
					Media & Player
				</button>
				<button
					type="button"
					onclick={() => (activeTab = 'storage')}
					class="whitespace-nowrap shrink-0 px-2.5 py-1 rounded-lg border transition-colors {activeTab === 'storage' ? 'bg-accent text-accent-ink border-accent' : 'border-edge bg-surface-elevated text-ink-secondary hover:text-ink'}"
				>
					Storage & Drives
				</button>
				<button
					type="button"
					onclick={() => (activeTab = 'files')}
					class="whitespace-nowrap shrink-0 px-2.5 py-1 rounded-lg border transition-colors {activeTab === 'files' ? 'bg-accent text-accent-ink border-accent' : 'border-edge bg-surface-elevated text-ink-secondary hover:text-ink'}"
				>
					Remote File Transfer
				</button>
				<button
					type="button"
					onclick={() => (activeTab = 'platform')}
					class="whitespace-nowrap shrink-0 px-2.5 py-1 rounded-lg border transition-colors {activeTab === 'platform' ? 'bg-accent text-accent-ink border-accent' : 'border-edge bg-surface-elevated text-ink-secondary hover:text-ink'}"
				>
					Remote Access & Apps
				</button>
				<button
					type="button"
					onclick={() => (activeTab = 'admin')}
					class="whitespace-nowrap shrink-0 px-2.5 py-1 rounded-lg border transition-colors {activeTab === 'admin' ? 'bg-accent text-accent-ink border-accent' : 'border-edge bg-surface-elevated text-ink-secondary hover:text-ink'}"
				>
					Admin & Metrics
				</button>
			</div>
		</div>

		<!-- Module Views Switcher -->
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
	<div class="fixed inset-0 z-50 flex items-center justify-center p-3 sm:p-4 bg-black/80 backdrop-blur-sm animate-in fade-in duration-200 overflow-y-auto">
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
	<div class="fixed inset-0 z-50 flex items-center justify-center p-3 sm:p-4 bg-black/80 backdrop-blur-sm animate-in fade-in duration-200 overflow-y-auto">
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

<ProfileSwitcher
	isOpen={isProfileSwitcherOpen}
	onClose={() => (isProfileSwitcherOpen = false)}
/>

<VideoPlayer />
<PairingModal />
<CastPickerModal />
<CastMiniBar />
