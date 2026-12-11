<script lang="ts">
	import Card from '$lib/components/Card.svelte';
	import Button from '$lib/components/Button.svelte';
	import Badge from '$lib/components/Badge.svelte';
	import Input from '$lib/components/Input.svelte';
	import { systemApi } from '$lib/api/system';
	import { auth } from '$lib/stores/auth.svelte';
	import { pairingStore } from '$lib/stores/pairing.svelte';
	import { toast } from '$lib/stores/toast.svelte';
	import type { RemoteAccessStatus } from '$lib/types/system';

	interface Props {
		currentOrigin?: string;
		onOpenLogin?: () => void;
	}

	let { currentOrigin = 'http://127.0.0.1:8080', onOpenLogin }: Props = $props();

	let status = $state<RemoteAccessStatus | null>(null);
	let domainInput = $state('');
	let webOriginsInput = $state('');
	let isLoading = $state(false);
	let isSaving = $state(false);
	let isApplyingTailscale = $state(false);
	let lastCommandHint = $state<string | null>(null);
	let feedbackMessage = $state<string | null>(null);

	$effect(() => {
		if (auth.isAdmin) {
			void refreshRemoteStatus();
		}
	});

	export async function refreshRemoteStatus() {
		isLoading = true;
		try {
			const res = await systemApi.getRemoteAccess();
			status = res;
			domainInput = res.canonical_url;
			webOriginsInput = (res.allowed_web_origins ?? []).join(', ');
		} catch (err: any) {
			feedbackMessage = err?.message || 'Unable to inspect remote access diagnostics';
		} finally {
			isLoading = false;
		}
	}

	async function saveDomain(overrideUrl?: string, preferredMode?: string) {
		const target = (overrideUrl ?? domainInput).trim();
		if (!target) {
			feedbackMessage = 'Enter a constant Hub domain or URL (e.g. https://media.yourdomain.com)';
			return;
		}
		isSaving = true;
		feedbackMessage = null;
		try {
			const origins = webOriginsInput
				.split(',')
				.map((s) => s.trim())
				.filter(Boolean);
			const updated = await systemApi.updateRemoteAccess(
				target,
				preferredMode,
				origins.length > 0 ? origins : undefined
			);
			status = updated;
			domainInput = updated.canonical_url;
			webOriginsInput = (updated.allowed_web_origins ?? []).join(', ');
			toast.info('Hub Domain Saved', `Pairing QR codes & apps now target ${updated.canonical_url}`);
		} catch (err: any) {
			feedbackMessage = err?.message || 'Failed saving canonical Hub domain';
		} finally {
			isSaving = false;
		}
	}

	async function handleApplyTailscale() {
		isApplyingTailscale = true;
		feedbackMessage = null;
		lastCommandHint = null;
		try {
			const res = await systemApi.applyTailscaleServe();
			status = res.status;
			domainInput = res.status.canonical_url;
			feedbackMessage = res.message;
			if (!res.applied) {
				lastCommandHint = res.command;
			} else {
				toast.info('Tailscale HTTPS Enabled', res.message);
			}
		} catch (err: any) {
			feedbackMessage = err?.message || 'Tailscale auto-configuration failed';
		} finally {
			isApplyingTailscale = false;
		}
	}

	function copyText(value: string) {
		if (typeof navigator !== 'undefined' && navigator.clipboard) {
			void navigator.clipboard.writeText(value);
			toast.info('Copied', value);
		}
	}

	let cloudflareLaunchUrl = $derived.by(() => {
		const hubTarget = (status?.recommended_client_url ?? domainInput ?? '').trim();
		const cfOrigin =
			(status?.allowed_web_origins ?? []).find((o) => o.includes('.pages.dev')) ||
			(typeof window !== 'undefined' && window.location.hostname.endsWith('.pages.dev')
				? window.location.origin
				: '');
		if (!hubTarget || !cfOrigin) return '';
		return `${cfOrigin.replace(/\/+$/, '')}/?hub=${encodeURIComponent(hubTarget)}`;
	});
</script>

<Card class="p-5 flex flex-col gap-4 border-edge bg-surface">
	<div class="flex flex-wrap items-center justify-between gap-2">
		<div>
			<div class="flex items-center gap-2">
				<h3 class="text-base font-bold text-ink">Remote Access &amp; Single-Domain Setup</h3>
				{#if status?.tailscale.serve_active && status.tailscale.https_certs_enabled}
					<Badge variant="success" size="sm">Tailscale HTTPS Ready</Badge>
				{:else if status?.canonical_url.startsWith('https://')}
					<Badge variant="success" size="sm">HTTPS Domain Configured</Badge>
				{:else}
					<Badge variant="warning" size="sm">Local / Manual Domain</Badge>
				{/if}
			</div>
			<p class="text-xs text-ink-muted mt-0.5">
				Set one constant domain so phones, tablets, Android TV, and desktop apps never change IPs or ports.
			</p>
		</div>

		{#if auth.isAdmin}
			<Button variant="ghost" size="sm" onclick={refreshRemoteStatus} loading={isLoading}>
				Re-Check Host
			</Button>
		{/if}
	</div>

	{#if !auth.isAdmin}
		<div class="p-4 rounded-xl bg-surface-inset border border-edge flex flex-col sm:flex-row sm:items-center justify-between gap-3">
			<div class="text-xs text-ink-secondary leading-relaxed">
				Currently serving from <span class="font-mono text-accent">{currentOrigin}</span>.
				Sign in as an Administrator to auto-detect LAN/Tailscale URLs and configure your permanent Hub domain.
			</div>
			{#if onOpenLogin}
				<Button variant="primary" size="sm" onclick={onOpenLogin}>
					Sign In as Admin
				</Button>
			{/if}
		</div>
	{:else if status}
		<!-- Canonical Hub URL Configurator -->
		<div class="p-4 rounded-xl bg-surface-inset border border-edge flex flex-col gap-3">
			<div class="flex flex-col sm:flex-row sm:items-end gap-2">
				<div class="flex-1">
					<Input
						label="Canonical Hub Domain (Encoded in QR & Mobile/TV Onboarding)"
						placeholder="https://daya.tail393c57.ts.net or https://media.yourdomain.com"
						bind:value={domainInput}
					/>
				</div>
				<Button
					variant="primary"
					size="sm"
					loading={isSaving}
					onclick={() => void saveDomain()}
				>
					Save Canonical Domain
				</Button>
			</div>

			<Input
				label="Allowed Cloudflare Pages / Custom Web Origins (CORS)"
				placeholder="https://universalmediahub.pages.dev, https://*.pages.dev"
				bind:value={webOriginsInput}
			/>
			<span class="text-[11px] text-ink-muted">
				HTTPS <code class="font-mono text-accent">https://*.pages.dev</code> origins are permitted automatically for Cloudflare Pages free-tier hosting. Add any custom Cloudflare domain above.
			</span>

			<!-- Quick Select Detected Endpoints -->
			<div class="flex flex-wrap items-center gap-1.5 text-[11px]">
				<span class="text-ink-muted mr-1">Detected URLs:</span>
				{#if status.tailscale.recommended_url}
					<button
						type="button"
						onclick={() => void saveDomain(status?.tailscale.recommended_url ?? '', 'tailscale')}
						class="px-2.5 py-1 rounded-md bg-accent/15 text-accent border border-accent/30 hover:bg-accent hover:text-accent-ink font-mono transition-colors"
					>
						Tailscale: {status.tailscale.recommended_url}
					</button>
				{/if}
				{#if status.lan_url}
					<button
						type="button"
						onclick={() => void saveDomain(status?.lan_url ?? '', 'lan')}
						class="px-2.5 py-1 rounded-md bg-surface-elevated text-ink-secondary border border-edge hover:text-ink font-mono transition-colors"
					>
						Home Wi-Fi: {status.lan_url}
					</button>
				{/if}
				<button
					type="button"
					onclick={() => copyText(status?.recommended_client_url ?? domainInput)}
					class="px-2.5 py-1 rounded-md bg-surface-elevated text-ink-muted border border-edge hover:text-ink transition-colors"
				>
					Copy URL
				</button>
			</div>
		</div>

		<!-- Host Network & Tailscale Diagnostics Grid -->
		<div class="grid grid-cols-1 md:grid-cols-2 gap-3 text-xs">
			<!-- Home Wi-Fi / LAN Card -->
			<div class="p-3.5 rounded-xl bg-surface-inset border border-edge flex flex-col gap-1.5">
				<div class="flex items-center justify-between">
					<span class="font-bold text-ink">1. Home Wi-Fi / LAN Bind</span>
					<Badge variant={status.is_lan_exposed ? 'success' : 'warning'} size="sm">
						{status.is_lan_exposed ? 'LAN Exposed' : 'Localhost Only'}
					</Badge>
				</div>
				<div class="text-ink-muted">
					Bind: <span class="font-mono text-ink">{status.bind_addr}</span>
					{#if status.lan_url}
						• Wi-Fi: <span class="font-mono text-accent">{status.lan_url}</span>
					{/if}
				</div>
				{#if !status.is_lan_exposed}
					<div class="text-[11px] text-amber-400">
						Restart `umh-host` with `--bind 0.0.0.0:8080` (or run `setup-windows.ps1`) so TVs & phones can connect over LAN.
					</div>
				{/if}
			</div>

			<!-- Tailscale Card -->
			<div class="p-3.5 rounded-xl bg-surface-inset border border-edge flex flex-col gap-2">
				<div class="flex items-center justify-between">
					<span class="font-bold text-ink">2. Tailscale Private HTTPS</span>
					{#if !status.tailscale.installed}
						<Badge variant="neutral" size="sm">Not Detected</Badge>
					{:else if status.tailscale.serve_active && status.tailscale.https_certs_enabled}
						<Badge variant="success" size="sm">HTTPS Active</Badge>
					{:else if status.tailscale.running}
						<Badge variant="warning" size="sm">Needs HTTPS Setup</Badge>
					{:else}
						<Badge variant="danger" size="sm">{status.tailscale.backend_state}</Badge>
					{/if}
				</div>

				{#if status.tailscale.installed}
					<div class="text-ink-muted space-y-0.5">
						{#if status.tailscale.dns_name}
							<div>MagicDNS: <span class="font-mono text-accent">{status.tailscale.dns_name}</span></div>
						{/if}
						<div>
							HTTPS Certificates:
							<span class={status.tailscale.https_certs_enabled ? 'text-status-success font-semibold' : 'text-amber-400 font-semibold'}>
								{status.tailscale.https_certs_enabled ? 'Enabled' : 'Disabled in Tailscale Admin'}
							</span>
						</div>
					</div>
					<div class="flex flex-wrap items-center gap-2 pt-1">
						{#if !status.tailscale.https_certs_enabled}
							<a
								href="https://login.tailscale.com/admin/dns"
								target="_blank"
								rel="noopener noreferrer"
								class="px-2.5 py-1 rounded-md text-[11px] font-semibold bg-amber-500/15 text-amber-300 border border-amber-500/30 hover:bg-amber-500/25"
							>
								1. Enable HTTPS Certs ↗
							</a>
						{/if}
						{#if !status.tailscale.serve_active}
							<a
								href={status.tailscale.admin_dns_url}
								target="_blank"
								rel="noopener noreferrer"
								class="px-2.5 py-1 rounded-md text-[11px] font-semibold bg-accent/15 text-accent border border-accent/30 hover:bg-accent/25"
							>
								Approve Tailscale Serve ↗
							</a>
						{/if}
						<Button
							variant="secondary"
							size="sm"
							loading={isApplyingTailscale}
							onclick={handleApplyTailscale}
						>
							{status.tailscale.serve_active ? 'Re-Apply Tailscale Serve' : '2. Enable Tailscale HTTPS'}
						</Button>
					</div>
					{#if cloudflareLaunchUrl}
						<div class="mt-1.5 flex items-center justify-between gap-2 bg-surface px-2.5 py-1.5 rounded-lg border border-edge">
							<span class="font-mono text-[10px] text-ink-secondary truncate">{cloudflareLaunchUrl}</span>
							<button
								type="button"
								class="text-[11px] font-semibold text-accent underline flex-shrink-0"
								onclick={() => copyText(cloudflareLaunchUrl)}
							>
								Copy Cloudflare Link
							</button>
						</div>
					{/if}
				{:else}
					<div class="text-ink-muted text-[11px]">
						Install Tailscale on this host + clients, or expose port 8080 via Cloudflare Tunnel (`cloudflared`) / Caddy.
					</div>
				{/if}
			</div>
		</div>

		{#if feedbackMessage}
			<div class="p-3 rounded-xl border border-edge bg-surface-elevated text-xs text-ink-secondary flex flex-col gap-1.5">
				<span>{feedbackMessage}</span>
				{#if lastCommandHint}
					<div class="flex items-center justify-between gap-2 bg-surface-inset px-2.5 py-1.5 rounded-lg border border-edge">
						<code class="font-mono text-accent text-[11px]">{lastCommandHint}</code>
						<button
							type="button"
							class="text-[11px] font-semibold text-ink underline"
							onclick={() => copyText(lastCommandHint ?? '')}
						>
							Copy Admin Command
						</button>
					</div>
				{/if}
			</div>
		{/if}

		{#if status.setup_steps.length > 0}
			<div class="p-3.5 rounded-xl bg-amber-500/5 border border-amber-500/25 flex flex-col gap-1.5">
				<span class="text-[11px] font-bold uppercase tracking-wider text-amber-400">Next Visual Setup Checklist</span>
				{#each status.setup_steps as step, idx}
					<div class="text-xs text-ink-secondary">
						{idx + 1}. {step}
					</div>
				{/each}
			</div>
		{/if}

		<div class="flex flex-wrap items-center justify-between gap-3 pt-1">
			<span class="text-[11px] text-ink-muted">
				Once saved, tap below to display a QR code &amp; 1-time code for your Phone, Tablet, or Android TV.
			</span>
			<Button variant="primary" size="sm" onclick={() => pairingStore.openModal('qr')}>
				Show Quick-Connect QR &amp; Code
			</Button>
		</div>
	{/if}
</Card>
