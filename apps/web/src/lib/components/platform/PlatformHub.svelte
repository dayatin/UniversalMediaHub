<script lang="ts">
	import { onMount } from 'svelte';
	import Card from '$lib/components/Card.svelte';
	import Button from '$lib/components/Button.svelte';
	import Badge from '$lib/components/Badge.svelte';
	import { api } from '$lib/api/client';
	import { systemApi } from '$lib/api/system';
	import { auth } from '$lib/stores/auth.svelte';
	import { pairingStore } from '$lib/stores/pairing.svelte';
	import { detectDeploymentMode, resolveDisplayVersion } from '$lib/utils/runtime';
	import RemoteAccessWizard from './RemoteAccessWizard.svelte';
	import type { HealthStatus } from '$lib/types/system';

	interface Props {
		onNavigate?: (tab: string) => void;
		onOpenLogin?: () => void;
		onOpenBootstrap?: () => void;
	}

	let { onNavigate, onOpenLogin, onOpenBootstrap }: Props = $props();

	let health = $state<HealthStatus | null>(null);
	let sysInfo = $state<Record<string, any> | null>(null);
	let isLoading = $state(false);
	let showDevTools = $state(false);
	let currentOrigin = $state('http://127.0.0.1:8080');
	let apiBaseUrl = $state('');
	let deploymentInfo = $derived(detectDeploymentMode(currentOrigin, apiBaseUrl));

	async function refreshDiagnostics() {
		isLoading = true;
		try {
			const [h, info] = await Promise.all([
				systemApi.getHealth().catch(() => null),
				systemApi.getInfo().catch(() => null)
			]);
			if (h) health = h;
			if (info) sysInfo = info as unknown as Record<string, any>;
		} finally {
			isLoading = false;
		}
	}

	onMount(() => {
		if (typeof window !== 'undefined') {
			currentOrigin = window.location.origin;
		}
		apiBaseUrl = api.getBaseUrl();
		void refreshDiagnostics();
	});

	const quickLinks = [
		{
			title: 'Media Library & Streaming',
			desc: 'Movies, Series, Music, Photos & DirectPlay / HLS video player',
			tab: 'media',
			badge: '4K / HLS',
			color: 'blue'
		},
		{
			title: 'Storage Studio & Onboarding',
			desc: 'Mount local disks, USB drives, Docker volumes & NAS shares safely',
			tab: 'storage',
			badge: 'VFS Sandbox',
			color: 'emerald'
		},
		{
			title: 'Universal Remote Files',
			desc: 'Browse folders, resumable .umh-staging uploads, HTTP 206 downloads & versions',
			tab: 'files',
			badge: 'BLAKE3',
			color: 'amber'
		},
		{
			title: 'Admin Console & Audit Logs',
			desc: 'Transcode concurrency supervisor, system metrics & tamper-evident audit chain',
			tab: 'admin',
			badge: 'SuperAdmin',
			color: 'purple'
		}
	];

	let clientPlatforms = $derived([
		{
			name: 'Web Application (SPA)',
			path: 'apps/web',
			stack: 'SvelteKit 2 • Svelte 5 • Tailwind • hls.js',
			status: 'Live Now',
			variant: 'success' as const,
			details: deploymentInfo.description,
			actionHint: `Mode: ${deploymentInfo.label} • ${currentOrigin}`
		},
		{
			name: 'Desktop Client',
			path: 'apps/desktop',
			stack: 'Flutter • Riverpod • libmpv (D3D11 / VA-API / Metal)',
			status: 'Windows / Linux / macOS',
			variant: 'info' as const,
			details: 'Frameless desktop shell with custom titlebar, sidebar navigation, Happy Eyeballs prober & diagnostics.',
			actionHint: 'cd apps/desktop && flutter run -d windows'
		},
		{
			name: 'Mobile Client',
			path: 'apps/mobile',
			stack: 'Flutter • Media3 (Android) • AVPlayer (iOS)',
			status: 'Android / iOS',
			variant: 'info' as const,
			details: 'Touch-first media & remote file client with profile switching, offline sync & QR pairing.',
			actionHint: 'cd apps/mobile && flutter build apk --release'
		},
		{
			name: 'Android TV Client',
			path: 'apps/tv',
			stack: 'Flutter TV • 5-Way D-Pad Focus • Leanback UI',
			status: 'Living Room TV',
			variant: 'info' as const,
			details: '10-foot hero spotlight & swimlane browsing engineered for D-pad remotes and passthrough audio.',
			actionHint: 'cd apps/tv && flutter build apk --release'
		},
		{
			name: 'Host & Blind Relay Daemons',
			path: 'services/host • services/relay',
			stack: 'Rust • Tokio • Axum 0.8 • FFmpeg Subprocess',
			status: 'Backend Core',
			variant: 'success' as const,
			details: 'Primary Hub HTTP/WS server (8080) paired with zero-knowledge Layer-4 relay (9090/9091) for CGNAT traversal.',
			actionHint: 'cargo run --bin umh-host -- -b 0.0.0.0:8080'
		},
		{
			name: 'SDKs, CLI & Wasm Plugins',
			path: 'crates/umh-sdk • packages/sdk-ts • sdk-py • umh-cli',
			stack: 'Rust • TypeScript • Python • Wasmtime PDK',
			status: 'Developer Ecosystem',
			variant: 'neutral' as const,
			details: 'Typed REST/WS SDKs, developer CLI (plugin validate, token generate, ping), and sandboxed Wasm plugin template.',
			actionHint: 'cargo run --bin umh-cli -- --help'
		}
	]);

	let architectureLayers = $derived([
		{
			layer: '1. Edge & Clients',
			crates: [`apps/web (${deploymentInfo.label})`, 'apps/desktop', 'apps/mobile', 'apps/tv', 'SDKs (Rust / TS / Py)'],
			summary: 'Unified authentication, media playback, file transfer & device pairing clients.'
		},
		{
			layer: '2. Reverse Proxy & Hybrid Networking',
			crates: ['Caddy / Nginx / Traefik', 'umh-networking', 'services/relay (9090/9091)'],
			summary: 'TLS termination, zero-buffer streaming, zero-PII mDNS, Happy Eyeballs 4-tier failover & CGNAT blind relay.'
		},
		{
			layer: '3. API Gateway & Security Boundary',
			crates: ['crates/umh-api', 'crates/umh-identity', 'crates/umh-crypto', 'crates/umh-security'],
			summary: 'Axum REST + WebSocket hub, Argon2id auth, Ed25519/X25519 pairing, RBAC & BLAKE3 hash-chained audit logs.'
		},
		{
			layer: '4. Storage, Media & Streaming Engines',
			crates: ['crates/umh-storage', 'crates/umh-media', 'crates/umh-streaming'],
			summary: 'StorageSandbox VFS, SQLite WAL dual-pool schema, .umh-staging/.umh-versions, 4-stage decision cascade & HLS.'
		},
		{
			layer: '5. Extensibility & Federation',
			crates: ['crates/umh-plugins (Wasmtime)', 'crates/umh-pdk', 'crates/umh-ai', 'crates/umh-federation'],
			summary: 'Fuel-metered Wasm plugin sandbox, consent-gated local AI foundation & read-only multi-hub federation.'
		}
	]);
</script>

<div class="flex flex-col gap-6">
	<!-- Section Header -->
	<div class="flex flex-col sm:flex-row items-start sm:items-center justify-between gap-4">
		<div class="flex items-center gap-3">
			<div class="w-10 h-10 rounded-xl bg-accent/15 border border-accent/30 flex items-center justify-center text-accent">
				<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 6a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2H6a2 2 0 01-2-2V6zM14 6a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2h-2a2 2 0 01-2-2V6zM4 16a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2H6a2 2 0 01-2-2v-2zM14 16a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2h-2a2 2 0 01-2-2v-2z" />
				</svg>
			</div>
			<div>
				<h2 class="text-xl sm:text-2xl font-bold tracking-tight text-ink flex flex-wrap items-center gap-2">
					Connected Apps &amp; Remote Hub
					<Badge variant="info">Multi-Device</Badge>
				</h2>
				<p class="text-xs text-ink-muted">
					Pair phones, tablets, desktops, and smart TVs, or access your media securely from outside your home network
				</p>
			</div>
		</div>

		<div class="flex flex-wrap items-center gap-2.5">
			<Button variant="secondary" size="sm" onclick={() => pairingStore.openModal('qr')}>
				Pair Device (QR / Code)
			</Button>
			<Button variant="ghost" size="sm" onclick={refreshDiagnostics} loading={isLoading}>
				Refresh Node Info
			</Button>
		</div>
	</div>

	<!-- Live Node Identity & Consumer Status Cards -->
	<div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-4">
		<Card class="p-4 flex flex-col gap-1 border-edge bg-surface">
			<span class="text-[11px] uppercase tracking-wider text-ink-muted">Node Status &amp; Role</span>
			<div class="flex items-center gap-2 mt-1">
				<span class="w-2 h-2 rounded-full bg-status-success"></span>
				<span class="text-sm font-bold text-ink">{health?.status ?? 'healthy'} • {sysInfo?.node_role ?? health?.node_role ?? 'PrimaryHub'}</span>
			</div>
			<span class="text-[11px] text-ink-muted font-mono truncate">{sysInfo?.os ?? 'host'} ({sysInfo?.arch ?? 'x86_64'}) • {resolveDisplayVersion(sysInfo)}</span>
		</Card>

		<Card class="p-4 flex flex-col gap-1 border-edge bg-surface">
			<span class="text-[11px] uppercase tracking-wider text-ink-muted">Device Fingerprint</span>
			<span class="text-sm font-bold text-accent font-mono mt-1">{health?.visual_fingerprint ?? 'UMH-DEV-...'}</span>
			<span class="text-[11px] text-ink-muted">Bootstrap: {auth.bootstrapPending ? 'Pending First Setup' : 'Admin Initialized'}</span>
		</Card>

		<Card class="p-4 flex flex-col gap-1 border-edge bg-surface">
			<span class="text-[11px] uppercase tracking-wider text-ink-muted">Account Session</span>
			<span class="text-sm font-bold text-ink mt-1">
				{auth.isAuthenticated ? `${auth.account?.username} (${auth.account?.role})` : 'Guest Mode'}
			</span>
			<div class="mt-1">
				{#if !auth.isAuthenticated}
					<button
						type="button"
						onclick={() => (auth.bootstrapPending ? onOpenBootstrap?.() : onOpenLogin?.())}
						class="text-[11px] text-accent hover:text-accent-hover underline"
					>
						{auth.bootstrapPending ? 'Complete First-Run Setup →' : 'Sign In as Administrator →'}
					</button>
				{:else}
					<span class="text-[11px] text-status-success">Authenticated session active</span>
				{/if}
			</div>
		</Card>
	</div>

	<!-- 1-Click Core Feature Shortcuts -->
	<div class="flex flex-col gap-3">
		<h3 class="text-sm font-bold uppercase tracking-wider text-ink-muted">Core Features & Quick Actions</h3>
		<div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
			{#each quickLinks as item}
				<button
					type="button"
					onclick={() => onNavigate?.(item.tab)}
					class="text-left p-4 rounded-2xl border border-edge bg-surface hover:bg-surface-elevated hover:border-accent/50 transition-all flex flex-col justify-between gap-3 group"
				>
					<div class="flex items-center justify-between gap-2 w-full">
						<span class="text-sm font-bold text-ink group-hover:text-accent transition-colors">{item.title}</span>
						<Badge variant="neutral" size="sm">{item.badge}</Badge>
					</div>
					<p class="text-xs text-ink-muted leading-relaxed">{item.desc}</p>
					<span class="text-[11px] font-semibold text-accent">Open #{item.tab} →</span>
				</button>
			{/each}
		</div>
	</div>

	<!-- Interactive Remote Access & Single-Domain Wizard -->
	<RemoteAccessWizard {currentOrigin} {onOpenLogin} />

	<!-- Consumer Client Devices & Quick Reference -->
	<div class="grid grid-cols-1 lg:grid-cols-3 gap-4">
		<!-- Supported Apps Summary (Consumer View) -->
		<Card class="lg:col-span-2 p-5 flex flex-col gap-4 border-edge bg-surface">
			<div class="flex items-center justify-between">
				<div>
					<h3 class="text-base font-bold text-ink">Supported Apps &amp; Devices</h3>
					<p class="text-xs text-ink-muted">Connect any screen to this Universal Media Hub instance</p>
				</div>
				<Badge variant="success" size="sm">4 Client Apps</Badge>
			</div>
			<div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
				{#each clientPlatforms.slice(0, 4) as app}
					<div class="p-3.5 rounded-xl bg-surface-inset border border-edge flex flex-col gap-1.5">
						<div class="flex items-center justify-between gap-2">
							<h4 class="text-sm font-bold text-ink">{app.name}</h4>
							<Badge variant={app.variant} size="sm">{app.status}</Badge>
						</div>
						<p class="text-xs text-ink-secondary leading-relaxed">{app.details}</p>
					</div>
				{/each}
			</div>
		</Card>

		<!-- Remote Access Options -->
		<Card class="p-5 flex flex-col gap-3 border-edge bg-surface">
			<h3 class="text-base font-bold text-ink">Remote Access Options</h3>
			<p class="text-xs text-ink-muted leading-relaxed">
				Access your media and files from phones, TVs, or outside your home network:
			</p>
			<div class="flex flex-col gap-2.5 text-xs">
				<div class="p-3 rounded-xl bg-surface-inset border border-edge">
					<div class="font-semibold text-ink">1. Home Wi-Fi / LAN</div>
					<div class="text-ink-muted text-[11px] mt-1">
						Open <span class="text-accent font-mono">{currentOrigin}</span> or scan a pairing QR code on any local device.
					</div>
				</div>
				<div class="p-3 rounded-xl bg-surface-inset border border-edge">
					<div class="font-semibold text-ink">2. Encrypted VPN (Tailscale / WireGuard)</div>
					<div class="text-ink-muted text-[11px] mt-1">
						Stream securely from anywhere without exposing router ports via your VPN mesh address.
					</div>
				</div>
				<div class="p-3 rounded-xl bg-surface-inset border border-edge">
					<div class="font-semibold text-ink">3. HTTPS Domain Reverse Proxy</div>
					<div class="text-ink-muted text-[11px] mt-1">
						Front your hub with Caddy, Nginx, or Traefik for automatic TLS certificates and zero-buffer streaming.
					</div>
				</div>
				<div class="p-3 rounded-xl bg-surface-inset border border-edge">
					<div class="font-semibold text-ink">4. Zero-Knowledge Relay Tunnel</div>
					<div class="text-ink-muted text-[11px] mt-1">
						Reach hubs behind strict carrier NAT (CGNAT) through an encrypted end-to-end relay node.
					</div>
				</div>
			</div>
		</Card>
	</div>

	<!-- Collapsible Developer & API Tools Drawer (hidden by default for clean consumer UX) -->
	<div class="rounded-2xl border border-edge bg-surface overflow-hidden">
		<button
			type="button"
			onclick={() => (showDevTools = !showDevTools)}
			aria-expanded={showDevTools}
			class="w-full px-5 py-4 flex items-center justify-between gap-3 text-left hover:bg-surface-elevated transition-colors"
		>
			<div class="flex items-center gap-3 min-w-0">
				<div class="w-8 h-8 rounded-lg bg-surface-elevated border border-edge flex items-center justify-center text-accent shrink-0">
					<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M10 20l4-16m4 4l4 4-4 4M6 16l-4-4 4-4" />
					</svg>
				</div>
				<div class="min-w-0">
					<h3 class="text-sm font-bold text-ink">Developer &amp; API Tools</h3>
					<p class="text-xs text-ink-muted truncate">OpenAPI specification, CLI commands, Rust/Flutter build instructions &amp; crate map</p>
				</div>
			</div>
			<div class="flex items-center gap-2 shrink-0">
				<Badge variant="neutral" size="sm">{showDevTools ? 'Hide' : 'Show Tools'}</Badge>
				<svg class="w-4 h-4 text-ink-muted transition-transform {showDevTools ? 'rotate-180' : ''}" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M19 9l-7 7-7-7" />
				</svg>
			</div>
		</button>

		{#if showDevTools}
			<div class="p-5 pt-2 border-t border-edge flex flex-col gap-6 bg-surface-inset/40">
				<!-- API Docs & Metrics -->
				<div class="flex flex-wrap items-center justify-between gap-3 p-4 rounded-xl bg-surface border border-edge">
					<div>
						<div class="text-xs font-bold text-ink">Interactive API Reference &amp; Metrics</div>
						<div class="text-[11px] text-ink-muted">Explore typed REST schemas, OpenAPI JSON, and Prometheus runtime counters</div>
					</div>
					<div class="flex flex-wrap gap-2">
						<a href="/docs" target="_blank" rel="noreferrer" class="px-2.5 py-1.5 rounded-lg bg-accent/15 border border-accent/35 text-xs font-medium text-accent hover:bg-accent/25">
							Scalar Docs (/docs)
						</a>
						<a href="/api/openapi.json" target="_blank" rel="noreferrer" class="px-2.5 py-1.5 rounded-lg bg-surface-elevated border border-edge text-xs font-medium text-ink-secondary hover:text-ink">
							OpenAPI JSON
						</a>
						<a href="/metrics" target="_blank" rel="noreferrer" class="px-2.5 py-1.5 rounded-lg bg-surface-elevated border border-edge text-xs font-medium text-ink-secondary hover:text-ink">
							/metrics
						</a>
					</div>
				</div>

				<!-- All Applications, Platforms & Tooling CLI Cards -->
				<div class="flex flex-col gap-3">
					<h4 class="text-xs font-bold uppercase tracking-wider text-ink-muted">Client Targets, Daemons &amp; SDK Commands</h4>
					<div class="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
						{#each clientPlatforms as app}
							<Card class="p-4 flex flex-col justify-between gap-3 border-edge bg-surface">
								<div class="flex flex-col gap-1.5">
									<div class="flex items-center justify-between gap-2">
										<h5 class="text-sm font-bold text-ink">{app.name}</h5>
										<Badge variant={app.variant} size="sm">{app.status}</Badge>
									</div>
									<div class="text-[11px] font-mono text-accent">{app.path}</div>
									<div class="text-[11px] text-ink-muted">{app.stack}</div>
									<p class="text-xs text-ink-secondary leading-relaxed mt-1">{app.details}</p>
								</div>
								<div class="p-2 rounded-lg bg-surface-inset border border-edge font-mono text-[11px] text-accent overflow-x-auto">
									{app.actionHint}
								</div>
							</Card>
						{/each}
					</div>
				</div>

				<!-- Architecture Layers -->
				<Card class="p-5 flex flex-col gap-4 border-edge bg-surface">
					<div class="flex items-center justify-between">
						<h4 class="text-sm font-bold text-ink">System Architecture &amp; Crate Map</h4>
						<Badge variant="info" size="sm">17 Rust Crates + 4 Client Apps</Badge>
					</div>
					<div class="flex flex-col gap-3">
						{#each architectureLayers as item}
							<div class="p-3 rounded-xl bg-surface-inset border border-edge flex flex-col gap-1.5">
								<div class="flex flex-wrap items-center justify-between gap-2">
									<span class="text-xs font-bold text-ink">{item.layer}</span>
									<div class="flex flex-wrap gap-1.5">
										{#each item.crates as crateName}
											<span class="px-2 py-0.5 rounded bg-surface-elevated text-[10px] font-mono text-accent border border-edge">
												{crateName}
											</span>
										{/each}
									</div>
								</div>
								<p class="text-[11px] text-ink-muted">{item.summary}</p>
							</div>
						{/each}
					</div>
				</Card>
			</div>
		{/if}
	</div>
</div>
