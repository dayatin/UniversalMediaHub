<script module lang="ts">
	let activeOwnerId: number | null = null;
	let nextOwnerId = 1;
</script>

<script lang="ts">
	import { api, type PendingHubOverride } from '$lib/api/client';
	import { authApi } from '$lib/api/auth';
	import { auth } from '$lib/stores/auth.svelte';
	import { toast } from '$lib/stores/toast.svelte';
	import { focusTrap } from '$lib/actions/focusTrap';
	import Button from '$lib/components/Button.svelte';
	import Badge from '$lib/components/Badge.svelte';

	const instanceId = nextOwnerId++;
	let isOwner = $state(false);
	let pending = $state<PendingHubOverride | null>(api.getPendingHubConfirmation());

	$effect(() => {
		if (activeOwnerId === null) {
			activeOwnerId = instanceId;
			isOwner = true;
		}
		const unsub = api.onPendingHubChange((next) => {
			pending = next;
		});
		return () => {
			unsub();
			if (activeOwnerId === instanceId) {
				activeOwnerId = null;
				isOwner = false;
			}
		};
	});

	async function handleConfirm() {
		if (!pending || pending.isProbing || !pending.targetUrl.startsWith('http')) return;
		const confirmedUrl = api.confirmPendingHub();
		try {
			const status = await authApi.getBootstrapStatus();
			auth.bootstrapPending = Boolean(status.bootstrap_pending);
		} catch {
			// Probe status remains best-effort after user approval
		}
		toast.success('Remote Hub Verified', `Connected to ${confirmedUrl}`);
	}

	async function handleReject() {
		await api.rejectPendingHub();
		toast.info('Hub Override Rejected', 'Kept default Hub connection without saving untrusted URL.');
	}
</script>

{#if isOwner && pending}
	<div
		class="fixed inset-0 z-[70] flex items-center justify-center p-4 bg-black/85 backdrop-blur-md animate-in fade-in duration-150"
		role="dialog"
		aria-modal="true"
		aria-label="Verify Remote Hub Fingerprint"
		use:focusTrap={{ onClose: handleReject }}
	>
		<div class="w-full max-w-lg rounded-2xl border border-amber-500/40 bg-surface p-6 shadow-2xl flex flex-col gap-5">
			<div class="flex items-start gap-3">
				<div class="w-10 h-10 shrink-0 rounded-xl bg-amber-500/15 border border-amber-500/35 flex items-center justify-center text-amber-500">
					<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 9v2m0 4h.01M10.29 3.86L1.82 18a2 2 0 001.71 3h16.94a2 2 0 001.71-3L13.71 3.86a2 2 0 00-3.42 0z" />
					</svg>
				</div>
				<div class="min-w-0 flex-1">
					<div class="flex items-center gap-2 flex-wrap">
						<h2 class="text-lg font-bold text-ink tracking-tight">Verify Remote Hub Endpoint</h2>
						<Badge variant={pending.pingReachable ? 'success' : pending.isProbing ? 'warning' : 'danger'} size="sm">
							{pending.isProbing ? 'Probing...' : pending.pingReachable ? 'Ping Verified' : 'Unreachable'}
						</Badge>
					</div>
					<p class="text-xs text-ink-muted mt-1">
						A <code class="font-mono text-accent">?hub=</code> link requested switching your API backend. Confirm the host fingerprint before trusting this server with credentials.
					</p>
				</div>
			</div>

			<div class="rounded-xl border border-edge bg-surface-inset p-4 flex flex-col gap-3 text-xs">
				<div class="flex flex-col gap-1">
					<span class="text-[11px] uppercase tracking-wider text-ink-muted font-semibold">Requested Hub URL</span>
					<code class="font-mono text-ink break-all bg-surface px-2.5 py-1.5 rounded-lg border border-edge">
						{pending.targetUrl}
					</code>
				</div>

				<div class="flex flex-col gap-1">
					<span class="text-[11px] uppercase tracking-wider text-ink-muted font-semibold">Host Cryptographic Fingerprint</span>
					{#if pending.isProbing}
						<span class="font-mono text-ink-muted">Probing /api/v1/system/ping...</span>
					{:else if pending.visualFingerprint}
						<code class="font-mono text-sm font-bold text-accent bg-accent/10 px-2.5 py-1.5 rounded-lg border border-accent/25">
							{pending.visualFingerprint}
						</code>
					{:else}
						<span class="font-mono text-red-500">
							Unavailable — Do not connect unless you control this endpoint
						</span>
					{/if}
				</div>

				{#if pending.nodeRole || pending.version}
					<div class="flex items-center justify-between text-[11px] text-ink-muted pt-1 border-t border-edge">
						<span>Node Role: <strong class="text-ink">{pending.nodeRole ?? 'Unknown'}</strong></span>
						{#if pending.version}
							<span>Version: <strong class="font-mono text-ink">v{pending.version}</strong></span>
						{/if}
					</div>
				{/if}

				{#if pending.probeError}
					<div class="rounded-lg bg-red-500/10 border border-red-500/30 p-2.5 text-red-700 dark:text-red-300">
						{pending.probeError}
					</div>
				{/if}
			</div>

			<p class="text-[11px] text-ink-muted">
				Match the <code class="font-mono text-ink">UMH-DEV-...</code> fingerprint against your host terminal output or Admin Console. Any active tokens from a prior Hub will be cleared on switch.
			</p>

			<div class="flex items-center justify-end gap-3 pt-2 border-t border-edge">
				<Button type="button" variant="ghost" onclick={handleReject}>
					Reject &amp; Keep Current
				</Button>
				<Button
					type="button"
					variant="primary"
					onclick={handleConfirm}
					disabled={pending.isProbing || !pending.targetUrl.startsWith('http')}
				>
					Trust &amp; Connect Hub
				</Button>
			</div>
		</div>
	</div>
{/if}
