<script lang="ts">
	import Badge from '../Badge.svelte';
	import Button from '../Button.svelte';
	import Card from '../Card.svelte';
	import { getNetworkDiagnostics, probeNetworkEndpoints, type NetworkDiagnosticsResponse } from '$lib/api/network';
	import { storageApi } from '$lib/api/storage';
	import type { StorageRootView } from '$lib/types/storage';
	import { pairingStore } from '$lib/stores/pairing.svelte';
	import { toast } from '$lib/stores/toast.svelte';

	interface Props {
		onNavigate: (tab: string) => void;
	}

	let { onNavigate }: Props = $props();

	let diagnostics = $state<NetworkDiagnosticsResponse | null>(null);
	let roots = $state<StorageRootView[]>([]);
	let loading = $state(true);
	let probing = $state(false);
	let errorMessage = $state<string | null>(null);

	let activeRootsCount = $derived(roots.filter((r) => r.status === 'Active').length);
	let offlineRootsCount = $derived(roots.filter((r) => r.status !== 'Active').length);

	async function loadMeshState() {
		loading = true;
		errorMessage = null;
		try {
			const [diagRes, rootsRes] = await Promise.allSettled([
				getNetworkDiagnostics(),
				storageApi.listRoots()
			]);
			if (diagRes.status === 'fulfilled') {
				diagnostics = diagRes.value;
			}
			if (rootsRes.status === 'fulfilled') {
				roots = rootsRes.value;
			}
		} catch (err) {
			errorMessage = err instanceof Error ? err.message : 'Unable to load mesh telemetry';
		} finally {
			loading = false;
		}
	}

	async function handleReprobe() {
		probing = true;
		try {
			const origin = typeof window !== 'undefined' ? window.location.origin : 'http://127.0.0.1:8080';
			await probeNetworkEndpoints([origin]);
			diagnostics = await getNetworkDiagnostics();
			toast.success('Transport fabric re-probed');
		} catch (err) {
			toast.error(err instanceof Error ? err.message : 'Network probe failed');
		} finally {
			probing = false;
		}
	}

	$effect(() => {
		void loadMeshState();
	});
</script>

<section class="flex flex-col gap-5" aria-label="Universal Device Mesh Dashboard">
	<div class="flex flex-wrap items-center justify-between gap-3">
		<div>
			<h1 class="text-xl font-bold tracking-tight text-ink">Universal Device Mesh</h1>
			<p class="text-xs text-ink-muted mt-0.5">
				Direct-first connectivity fabric, authorized storage sources, QR device pairing &amp; transfer center.
			</p>
		</div>
		<div class="flex flex-wrap items-center gap-2">
			<Button variant="primary" size="sm" onclick={() => pairingStore.openModal()}>
				Pair Device (QR / Code)
			</Button>
			<Button variant="secondary" size="sm" onclick={() => onNavigate('storage')}>
				Add Folder / Drive
			</Button>
			<Button variant="secondary" size="sm" onclick={() => onNavigate('files')}>
				Transfer Center
			</Button>
			<Button variant="ghost" size="sm" disabled={probing} onclick={handleReprobe}>
				{probing ? 'Probing...' : 'Re-Probe Mesh'}
			</Button>
		</div>
	</div>

	{#if errorMessage}
		<div role="alert" class="rounded-xl border border-red-500/40 bg-red-500/10 px-4 py-3 text-xs text-red-200">
			{errorMessage}
		</div>
	{/if}

	<!-- Connectivity & Storage Summary Grid -->
	<div class="grid grid-cols-1 md:grid-cols-3 gap-4">
		<Card>
			<div class="flex items-center justify-between">
				<span class="text-xs font-semibold uppercase tracking-wider text-ink-muted">Active Transport</span>
				<Badge variant={diagnostics?.active_transport ? 'success' : 'neutral'} size="sm">
					{diagnostics?.active_transport?.kind ?? 'Direct Origin'}
				</Badge>
			</div>
			<p class="mt-2 text-sm font-mono text-ink truncate">
				{diagnostics?.active_transport?.endpoint ?? (typeof window !== 'undefined' ? window.location.origin : 'local')}
			</p>
			<p class="mt-1 text-xs text-ink-muted">
				RTT: {diagnostics?.active_transport ? `${diagnostics.active_transport.rtt_ms} ms` : 'Local'} ·
				Roaming events: {diagnostics?.roaming_events ?? 0}
			</p>
		</Card>

		<Card>
			<div class="flex items-center justify-between">
				<span class="text-xs font-semibold uppercase tracking-wider text-ink-muted">Storage Sources</span>
				<Badge variant={offlineRootsCount > 0 ? 'warning' : 'success'} size="sm">
					{activeRootsCount} Online / {offlineRootsCount} Offline
				</Badge>
			</div>
			<p class="mt-2 text-2xl font-bold text-ink">{roots.length}</p>
			<p class="mt-1 text-xs text-ink-muted">
				Local folders, removable USB drives &amp; OpenDAL cloud/NAS buckets.
			</p>
		</Card>

		<Card>
			<div class="flex items-center justify-between">
				<span class="text-xs font-semibold uppercase tracking-wider text-ink-muted">Fallback Cascade</span>
				<Badge variant="info" size="sm">Direct-First</Badge>
			</div>
			<p class="mt-2 text-xs font-mono text-ink leading-relaxed">
				{(diagnostics?.fallback_order ?? ['DirectLan', 'Overlay', 'WebRtcP2p', 'BlindRelay']).join(' → ')}
			</p>
			<p class="mt-1 text-xs text-ink-muted">
				Media bytes stay on LAN, Tailscale/WireGuard, P2P, or E2EE relay.
			</p>
		</Card>
	</div>

	<!-- Connected Storage Nodes & Roots -->
	<Card>
		<div class="flex items-center justify-between mb-3">
			<h2 class="text-sm font-semibold text-ink">Authorized Storage Sources &amp; Permissions</h2>
			<Button variant="ghost" size="sm" onclick={() => onNavigate('storage')}>
				Manage Roots &amp; ACLs →
			</Button>
		</div>

		{#if loading}
			<p class="text-xs text-ink-muted py-4">Loading mesh storage sources...</p>
		{:else if roots.length === 0}
			<div class="py-6 text-center">
				<p class="text-xs text-ink-muted">No storage roots enrolled on this node yet.</p>
				<div class="mt-3">
					<Button variant="primary" size="sm" onclick={() => onNavigate('storage')}>
						Enroll First Folder or Drive
					</Button>
				</div>
			</div>
		{:else}
			<div class="divide-y divide-edge">
				{#each roots as root (root.root_id)}
					<div class="py-3 flex flex-wrap items-center justify-between gap-2">
						<div class="min-w-0">
							<p class="text-sm font-medium text-ink truncate">{root.name}</p>
							<p class="text-xs font-mono text-ink-muted truncate">{root.canonical_host_path}</p>
						</div>
						<div class="flex items-center gap-2">
							<Badge variant="neutral" size="sm">{root.storage_class}</Badge>
							<Badge variant="info" size="sm">{root.access_mode}</Badge>
							<Badge variant={root.status === 'Active' ? 'success' : 'warning'} size="sm">
								{root.status}
							</Badge>
						</div>
					</div>
				{/each}
			</div>
		{/if}
	</Card>

	<!-- Honest Browser / PWA Capability Notice -->
	<div class="rounded-xl border border-edge bg-surface-elevated/60 px-4 py-3 text-xs text-ink-muted">
		<strong class="text-ink">PWA Client Mode:</strong> This installable web app provides zero-install browsing, streaming, QR pairing, and file transfers. Browser sandboxes cannot run persistent TCP storage daemons — install <code class="font-mono text-ink">umh-node</code> or <code class="font-mono text-ink">umh-host</code> on Windows, Linux, or macOS to serve local folders and drives 24/7.
	</div>
</section>
