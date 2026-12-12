<script lang="ts">
	import { auth } from '$lib/stores/auth.svelte';
	import { api } from '$lib/api/client';
	import { authApi } from '$lib/api/auth';
	import Card from '$lib/components/Card.svelte';
	import Input from '$lib/components/Input.svelte';
	import Button from '$lib/components/Button.svelte';

	interface Props {
		onSuccess?: () => void;
		onSwitchToBootstrap?: () => void;
	}

	let { onSuccess, onSwitchToBootstrap }: Props = $props();

	let username = $state('');
	let password = $state('');
	let errorMessage = $state<string | null>(null);
	let showServerConfig = $state(
		typeof window !== 'undefined' &&
			!api.getBaseUrl() &&
			(window.location.hostname.endsWith('.pages.dev') ||
				window.location.hostname.endsWith('.workers.dev'))
	);
	let serverUrlInput = $state(api.getBaseUrl());
	let serverStatusNote = $state<string | null>(null);

	$effect(() => {
		if (!showServerConfig) {
			serverUrlInput = api.getBaseUrl();
		}
	});

	async function connectToHubUrl(rawUrl: string) {
		serverStatusNote = null;
		errorMessage = null;
		const probe = await api.probeHubEndpoint(rawUrl);
		if (!probe.targetUrl) {
			serverStatusNote = probe.probeError || 'Invalid Hub URL';
			return;
		}
		api.setBaseUrl(probe.targetUrl, true);
		serverUrlInput = api.getBaseUrl();
		if (probe.pingReachable) {
			try {
				const status = await authApi.getBootstrapStatus();
				auth.bootstrapPending = Boolean(status.bootstrap_pending);
			} catch {
				// Best-effort status check after ping succeeded
			}
			const fpNote = probe.visualFingerprint ? ` • Fingerprint ${probe.visualFingerprint}` : '';
			serverStatusNote = `Connected to ${api.getBaseUrl() || 'current origin'}${fpNote}`;
			showServerConfig = false;
		} else {
			serverStatusNote =
				probe.probeError ||
				'Hub endpoint saved, but probe failed (ensure umh-host is running and CORS/HTTPS allows access)';
		}
	}

	async function handleSaveServerEndpoint() {
		await connectToHubUrl(serverUrlInput);
	}

	async function handleSubmit(e: SubmitEvent) {
		e.preventDefault();
		if (api.getPendingHubConfirmation()) {
			errorMessage = 'Please confirm or reject the pending ?hub= host fingerprint before signing in.';
			return;
		}
		if (!username.trim() || !password) {
			errorMessage = 'Please enter both username and password';
			return;
		}

		errorMessage = null;
		try {
			await auth.login({ username: username.trim(), password });
			if (onSuccess) {
				onSuccess();
			}
		} catch (err: any) {
			const msg = String(err?.message || '');
			const isStaticPagesUnlinked =
				!api.getBaseUrl() &&
				typeof window !== 'undefined' &&
				(window.location.hostname.endsWith('.pages.dev') ||
					window.location.hostname.endsWith('.workers.dev'));
			if (isStaticPagesUnlinked || msg === 'Unknown server error') {
				showServerConfig = true;
				errorMessage =
					'Cloudflare Web UI is not connected to a running umh-host backend yet. Enter your Hub URL (e.g. Tailscale HTTPS or http://127.0.0.1:8080) above and click Save & Connect Hub.';
			} else {
				errorMessage = msg || 'Authentication failed. Please verify credentials.';
			}
		}
	}
</script>

<Card class="w-full max-w-md mx-auto p-6 sm:p-8 flex flex-col gap-6 shadow-2xl border-edge bg-surface/95 backdrop-blur-xl">
	<!-- Header -->
	<div class="flex flex-col gap-2 text-center items-center">
		<div class="w-12 h-12 rounded-xl bg-gradient-to-tr from-blue-600 to-indigo-500 flex items-center justify-center text-white shadow-lg shadow-blue-500/20 mb-1">
			<svg class="w-6 h-6" fill="none" stroke="currentColor" viewBox="0 0 24 24">
				<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 15v2m-6 4h12a2 2 0 002-2v-6a2 2 0 00-2-2H6a2 2 0 00-2 2v6a2 2 0 002 2zm10-10V7a4 4 0 00-8 0v4h8z" />
			</svg>
		</div>
		<h2 class="text-2xl font-bold tracking-tight text-ink">Sign In to UMH</h2>
		<p class="text-xs text-ink-muted">Enter your credentials to access your personal media and files</p>
		<div class="flex items-center gap-2 text-[11px] text-ink-muted bg-surface-inset px-2.5 py-1 rounded-lg border border-edge">
			<span>Hub: <strong class="font-mono text-ink">{api.getBaseUrl() || 'Current Host'}</strong></span>
			<button
				type="button"
				onclick={() => (showServerConfig = !showServerConfig)}
				class="text-accent hover:text-accent-hover font-semibold underline"
			>
				{showServerConfig ? 'Hide' : 'Change'}
			</button>
		</div>
	</div>

	{#if showServerConfig}
		<div class="rounded-xl bg-surface-inset border border-edge p-3 flex flex-col gap-2">
			<Input
				label="Hub Backend Domain Override (Cloudflare Tunnel / Tailscale / LAN)"
				placeholder="https://api.yourdomain.com or http://127.0.0.1:8080"
				bind:value={serverUrlInput}
			/>
			<div class="flex flex-wrap items-center justify-between gap-2">
				<div class="flex items-center gap-2.5">
					<button
						type="button"
						class="text-[11px] text-accent hover:text-accent-hover underline font-medium"
						onclick={() => void connectToHubUrl('http://127.0.0.1:8080')}
					>
						Use Local PC (127.0.0.1:8080)
					</button>
					<button
						type="button"
						class="text-[11px] text-ink-muted hover:text-ink underline"
						onclick={async () => {
							await api.resetToDefaultOrigin();
							serverUrlInput = api.getBaseUrl();
							serverStatusNote = `Reset to default (${serverUrlInput || 'current origin'})`;
						}}
					>
						Reset
					</button>
				</div>
				<Button type="button" variant="secondary" size="sm" onclick={handleSaveServerEndpoint}>
					Save &amp; Connect Hub
				</Button>
			</div>
			{#if serverStatusNote}
				<p class="text-[11px] text-accent">{serverStatusNote}</p>
			{/if}
		</div>
	{/if}

	<!-- Error Alert -->
	{#if errorMessage}
		<div class="rounded-lg bg-red-500/10 border border-red-500/35 p-3 text-xs text-red-700 dark:text-red-300 flex items-center gap-2">
			<svg class="w-4 h-4 flex-shrink-0" fill="none" stroke="currentColor" viewBox="0 0 24 24">
				<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 8v4m0 4h.01M21 12a9 9 0 11-18 0 9 9 0 0118 0z" />
			</svg>
			<span>{errorMessage}</span>
		</div>
	{/if}

	<!-- Form -->
	<form onsubmit={handleSubmit} class="flex flex-col gap-4">
		<Input
			label="Username"
			placeholder="admin, user..."
			required={true}
			bind:value={username}
			disabled={auth.isLoading}
		/>

		<Input
			label="Password"
			type="password"
			placeholder="••••••••••••"
			required={true}
			bind:value={password}
			disabled={auth.isLoading}
		/>

		<div class="pt-2">
			<Button
				type="submit"
				variant="primary"
				size="lg"
				class="w-full"
				loading={auth.isLoading}
			>
				Sign In
			</Button>
		</div>
	</form>

	<!-- Footer / Switch to Bootstrap -->
	{#if onSwitchToBootstrap && auth.bootstrapPending}
		<div class="text-center pt-2 border-t border-edge">
			<button
				type="button"
				onclick={onSwitchToBootstrap}
				class="text-xs text-accent hover:text-accent-hover font-medium transition-colors"
			>
				First time setup? Redeem single-use bootstrap token →
			</button>
		</div>
	{/if}
</Card>
