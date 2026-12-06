<script lang="ts">
	import { onMount } from 'svelte';
	import Card from '$lib/components/Card.svelte';
	import Button from '$lib/components/Button.svelte';
	import Badge from '$lib/components/Badge.svelte';
	import { systemApi } from '$lib/api/system';
	import { auth } from '$lib/stores/auth.svelte';
	import { pairingStore } from '$lib/stores/pairing.svelte';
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
	let currentOrigin = $state('http://127.0.0.1:8080');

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
			details: 'Embedded single-binary UI served directly by umh-host with zero external dependencies.',
			actionHint: `Active at ${currentOrigin}`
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

	const architectureLayers = [
		{
			layer: '1. Edge & Clients',
			crates: ['apps/web (Embedded SPA)', 'apps/desktop', 'apps/mobile', 'apps/tv', 'SDKs (Rust / TS / Py)'],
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
	];
</script>

<div class="flex flex-col gap-6">
	<!-- Section Header -->
	<div class="flex flex-col sm:flex-row items-start sm:items-center justify-between gap-4">
		<div class="flex items-center gap-3">
			<div class="w-10 h-10 rounded-xl bg-indigo-500/15 border border-indigo-500/30 flex items-center justify-center text-indigo-400">
				<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 6a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2H6a2 2 0 01-2-2V6zM14 6a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2h-2a2 2 0 01-2-2V6zM4 16a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2H6a2 2 0 01-2-2v-2zM14 16a2 2 0 012-2h2a2 2 0 012 2v2a2 2 0 01-2 2h-2a2 2 0 01-2-2v-2z" />
				</svg>
			</div>
			<div>
				<h2 class="text-2xl font-bold tracking-tight text-white flex items-center gap-2">
					Apps, Platforms & Architecture Hub
					<Badge variant="info">Unified Navigation</Badge>
				</h2>
				<p class="text-xs text-gray-400">
					One-click access to all UMH features, device pairing, API docs, client platforms, remote URLs & system architecture
				</p>
			</div>
		</div>

		<div class="flex items-center gap-2.5">
			<Button variant="secondary" size="sm" onclick={() => pairingStore.openModal('qr')}>
				Pair Device (QR / Code)
			</Button>
			<Button variant="ghost" size="sm" onclick={refreshDiagnostics} loading={isLoading}>
				Refresh Node Info
			</Button>
		</div>
	</div>

	<!-- Live Node Identity & Endpoints Banner -->
	<div class="grid grid-cols-1 md:grid-cols-4 gap-4">
		<Card class="p-4 flex flex-col gap-1 border-gray-800 bg-gray-900/70">
			<span class="text-[11px] uppercase tracking-wider text-gray-400">Node Status & Role</span>
			<div class="flex items-center gap-2 mt-1">
				<span class="w-2 h-2 rounded-full bg-emerald-400"></span>
				<span class="text-sm font-bold text-white">{health?.status ?? 'healthy'} • {sysInfo?.node_role ?? health?.node_role ?? 'PrimaryHub'}</span>
			</div>
			<span class="text-[11px] text-gray-400 font-mono truncate">{sysInfo?.os ?? 'host'} ({sysInfo?.arch ?? 'x86_64'}) • v{sysInfo?.version ?? '0.1.0'}</span>
		</Card>

		<Card class="p-4 flex flex-col gap-1 border-gray-800 bg-gray-900/70">
			<span class="text-[11px] uppercase tracking-wider text-gray-400">Device Fingerprint</span>
			<span class="text-sm font-bold text-blue-300 font-mono mt-1">{health?.visual_fingerprint ?? 'UMH-DEV-...'}</span>
			<span class="text-[11px] text-gray-400">Bootstrap: {auth.bootstrapPending ? 'Pending First Setup' : 'Admin Initialized'}</span>
		</Card>

		<Card class="p-4 flex flex-col gap-1 border-gray-800 bg-gray-900/70">
			<span class="text-[11px] uppercase tracking-wider text-gray-400">Account Session</span>
			<span class="text-sm font-bold text-white mt-1">
				{auth.isAuthenticated ? `${auth.account?.username} (${auth.account?.role})` : 'Guest Mode'}
			</span>
			<div class="mt-1">
				{#if !auth.isAuthenticated}
					<button
						type="button"
						onclick={() => (auth.bootstrapPending ? onOpenBootstrap?.() : onOpenLogin?.())}
						class="text-[11px] text-blue-400 hover:text-blue-300 underline"
					>
						{auth.bootstrapPending ? 'Complete First-Run Setup →' : 'Sign In as Administrator →'}
					</button>
				{:else}
					<span class="text-[11px] text-emerald-400">Full API & VFS permissions active</span>
				{/if}
			</div>
		</Card>

		<Card class="p-4 flex flex-col gap-1 border-gray-800 bg-gray-900/70">
			<span class="text-[11px] uppercase tracking-wider text-gray-400">API & Observability</span>
			<div class="flex flex-wrap gap-2 mt-1.5">
				<a href="/docs" target="_blank" rel="noreferrer" class="px-2 py-1 rounded bg-blue-500/15 border border-blue-500/30 text-[11px] text-blue-300 hover:bg-blue-500/25">
					Scalar Docs (/docs)
				</a>
				<a href="/api/openapi.json" target="_blank" rel="noreferrer" class="px-2 py-1 rounded bg-gray-800 border border-gray-700 text-[11px] text-gray-300 hover:text-white">
					OpenAPI JSON
				</a>
				<a href="/metrics" target="_blank" rel="noreferrer" class="px-2 py-1 rounded bg-gray-800 border border-gray-700 text-[11px] text-gray-300 hover:text-white">
					/metrics
				</a>
			</div>
		</Card>
	</div>

	<!-- 1-Click Core Feature Shortcuts -->
	<div class="flex flex-col gap-3">
		<h3 class="text-sm font-bold uppercase tracking-wider text-gray-400">Core Features & Quick Actions</h3>
		<div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
			{#each quickLinks as item}
				<button
					type="button"
					onclick={() => onNavigate?.(item.tab)}
					class="text-left p-4 rounded-2xl border border-gray-800 bg-gray-900/60 hover:bg-gray-800/70 hover:border-blue-500/40 transition-all flex flex-col justify-between gap-3 group"
				>
					<div class="flex items-center justify-between gap-2 w-full">
						<span class="text-sm font-bold text-white group-hover:text-blue-300 transition-colors">{item.title}</span>
						<Badge variant="neutral" size="sm">{item.badge}</Badge>
					</div>
					<p class="text-xs text-gray-400 leading-relaxed">{item.desc}</p>
					<span class="text-[11px] font-semibold text-blue-400">Open #{item.tab} →</span>
				</button>
			{/each}
		</div>
	</div>

	<!-- Cross-Platform Apps & Clients -->
	<div class="flex flex-col gap-3">
		<h3 class="text-sm font-bold uppercase tracking-wider text-gray-400">All Applications, Platforms & Tooling</h3>
		<div class="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
			{#each clientPlatforms as app}
				<Card class="p-5 flex flex-col justify-between gap-3 border-gray-800 bg-gray-900/60">
					<div class="flex flex-col gap-2">
						<div class="flex items-center justify-between gap-2">
							<h4 class="text-sm font-bold text-white">{app.name}</h4>
							<Badge variant={app.variant} size="sm">{app.status}</Badge>
						</div>
						<div class="text-[11px] font-mono text-blue-300/90">{app.path}</div>
						<div class="text-[11px] text-gray-400">{app.stack}</div>
						<p class="text-xs text-gray-300 leading-relaxed mt-1">{app.details}</p>
					</div>
					<div class="p-2 rounded-lg bg-gray-950 border border-gray-800 font-mono text-[11px] text-cyan-300 overflow-x-auto">
						{app.actionHint}
					</div>
				</Card>
			{/each}
		</div>
	</div>

	<!-- System Architecture & Remote Access -->
	<div class="grid grid-cols-1 lg:grid-cols-3 gap-4">
		<!-- Architecture Layers -->
		<Card class="lg:col-span-2 p-5 flex flex-col gap-4 border-gray-800 bg-gray-900/60">
			<div class="flex items-center justify-between">
				<h3 class="text-base font-bold text-white">System Architecture & Crate Map</h3>
				<Badge variant="info" size="sm">17 Rust Crates + 4 Client Apps</Badge>
			</div>
			<div class="flex flex-col gap-3">
				{#each architectureLayers as item}
					<div class="p-3 rounded-xl bg-gray-950/70 border border-gray-800/80 flex flex-col gap-1.5">
						<div class="flex flex-wrap items-center justify-between gap-2">
							<span class="text-xs font-bold text-white">{item.layer}</span>
							<div class="flex flex-wrap gap-1.5">
								{#each item.crates as crateName}
									<span class="px-2 py-0.5 rounded bg-gray-800 text-[10px] font-mono text-blue-300 border border-gray-700/80">
										{crateName}
									</span>
								{/each}
							</div>
						</div>
						<p class="text-[11px] text-gray-400">{item.summary}</p>
					</div>
				{/each}
			</div>
		</Card>

		<!-- Remote Access Cheat Sheet -->
		<Card class="p-5 flex flex-col gap-3 border-gray-800 bg-gray-900/60">
			<h3 class="text-base font-bold text-white">Remote Access Options</h3>
			<p class="text-xs text-gray-400 leading-relaxed">
				Access your media and files from phones, TVs, or outside your home network:
			</p>
			<div class="flex flex-col gap-2.5 text-xs">
				<div class="p-3 rounded-xl bg-gray-950/70 border border-gray-800">
					<div class="font-semibold text-white">1. Home Wi-Fi / LAN</div>
					<div class="text-gray-400 text-[11px] mt-1">
						Run <code class="text-blue-300">umh-host -b 0.0.0.0:8080</code> and open <code class="text-blue-300">http://&lt;HOST-LAN-IP&gt;:8080</code>.
					</div>
				</div>
				<div class="p-3 rounded-xl bg-gray-950/70 border border-gray-800">
					<div class="font-semibold text-white">2. Encrypted VPN (Tailscale / WireGuard)</div>
					<div class="text-gray-400 text-[11px] mt-1">
						Connect from anywhere without router port forwarding using your Tailscale IP or <code class="text-blue-300">tailscale serve</code>.
					</div>
				</div>
				<div class="p-3 rounded-xl bg-gray-950/70 border border-gray-800">
					<div class="font-semibold text-white">3. HTTPS Domain Reverse Proxy</div>
					<div class="text-gray-400 text-[11px] mt-1">
						Use <code class="text-blue-300">packaging/reverse-proxy/Caddyfile</code>, <code class="text-blue-300">nginx.conf</code>, or <code class="text-blue-300">traefik.yml</code> for automatic TLS & zero-buffer streaming.
					</div>
				</div>
				<div class="p-3 rounded-xl bg-gray-950/70 border border-gray-800">
					<div class="font-semibold text-white">4. Self-Hosted Blind Relay</div>
					<div class="text-gray-400 text-[11px] mt-1">
						Deploy <code class="text-blue-300">umh-relay</code> on a VPS (ports <code class="text-blue-300">9090/9091</code>) for CGNAT environments.
					</div>
				</div>
			</div>
		</Card>
	</div>
</div>
