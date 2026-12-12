<script lang="ts">
	import { api } from '$lib/api/client';
	import { storage } from '$lib/stores/storage.svelte';
	import { toast } from '$lib/stores/toast.svelte';
	import { encodeQrSvg } from '$lib/utils/qr';
	import { focusTrap } from '$lib/actions/focusTrap';
	import Button from '$lib/components/Button.svelte';
	import Badge from '$lib/components/Badge.svelte';
	import Input from '$lib/components/Input.svelte';
	import {
		buildAgentConnectUri,
		buildAgentOnboardingCommands,
		formatPairingCountdown,
		type AgentPairingTicketResponse,
		type EnrolledAgentSummary
	} from './agentWizardUtils';

	interface Props {
		isOpen: boolean;
		onClose: () => void;
		onPaired?: () => void;
	}

	let { isOpen, onClose, onPaired }: Props = $props();

	let activePlatform = $state<'powershell' | 'bash' | 'docker'>('powershell');
	let ticket = $state<AgentPairingTicketResponse | null>(null);
	let enrolledAgents = $state<EnrolledAgentSummary[]>([]);
	let initialAgentCount = $state(0);
	let isGenerating = $state(false);
	let errorMsg = $state('');
	let copiedKey = $state<string | null>(null);

	let watchDir = $state('');
	let nodeName = $state('');
	let useTailscaleMtls = $state(false);
	let nowSec = $state(Math.floor(Date.now() / 1000));

	function resolveHubUrl(): string {
		const clientUrl = api.getBaseUrl();
		if (clientUrl) return clientUrl;
		if (storage.nodeIdentity?.endpoint_url) return storage.nodeIdentity.endpoint_url;
		if (typeof window !== 'undefined' && window.location?.origin) return window.location.origin;
		return 'http://127.0.0.1:8080';
	}

	async function issueFreshCode() {
		isGenerating = true;
		errorMsg = '';
		try {
			const res = await api.post<AgentPairingTicketResponse>('/api/v1/federation/agent/pairing-code', {
				ttl_secs: 300,
				hub_endpoint_url: resolveHubUrl()
			});
			ticket = res;
			nowSec = Math.floor(Date.now() / 1000);
		} catch (err: any) {
			errorMsg = err?.message || 'Unable to generate 5-minute remote device pairing code';
			toast.danger('Pairing Code Failed', errorMsg);
		} finally {
			isGenerating = false;
		}
	}

	async function pollAgents() {
		try {
			const list = await api.get<EnrolledAgentSummary[]>('/api/v1/federation/agents');
			if (Array.isArray(list)) {
				if (list.length > initialAgentCount && initialAgentCount >= 0 && ticket) {
					toast.success('Remote Device Paired', 'StorageAgent connected and syncing folder index');
					initialAgentCount = list.length;
					onPaired?.();
				}
				enrolledAgents = list;
			}
		} catch {
			// Ignore transient poll errors while waiting for remote agent
		}
	}

	$effect(() => {
		if (!isOpen) return;
		if (typeof navigator !== 'undefined') {
			const plat = (navigator.platform || navigator.userAgent || '').toLowerCase();
			if (plat.includes('win')) {
				activePlatform = 'powershell';
			} else if (plat.includes('linux') || plat.includes('mac')) {
				activePlatform = 'bash';
			}
		}
		void (async () => {
			try {
				const initial = await api.get<EnrolledAgentSummary[]>('/api/v1/federation/agents');
				if (Array.isArray(initial)) {
					enrolledAgents = initial;
					initialAgentCount = initial.length;
				}
			} catch {
				initialAgentCount = 0;
			}
			await issueFreshCode();
		})();
	});

	$effect(() => {
		if (!isOpen) return;
		const tickTimer = setInterval(() => {
			nowSec = Math.floor(Date.now() / 1000);
		}, 1000);
		const pollTimer = setInterval(() => {
			void pollAgents();
		}, 4000);
		return () => {
			clearInterval(tickTimer);
			clearInterval(pollTimer);
		};
	});

	let countdownLabel = $derived(
		ticket ? formatPairingCountdown(ticket.expires_at_sec, nowSec) : '05:00'
	);

	let remainingSecs = $derived(ticket ? Math.max(0, ticket.expires_at_sec - nowSec) : 300);

	let qrConnectUri = $derived(ticket ? buildAgentConnectUri(ticket, nodeName) : '');

	let renderedQr = $derived.by(() => {
		if (!qrConnectUri) return null;
		try {
			return encodeQrSvg(qrConnectUri);
		} catch {
			return null;
		}
	});

	let commands = $derived(
		ticket
			? buildAgentOnboardingCommands({
					hubUrl: ticket.hub_endpoint_url || resolveHubUrl(),
					pairCode: ticket.pair_code,
					watchDir,
					nodeName,
					useTailscaleMtls
				})
			: { powershell: '', bash: '', docker: '' }
	);

	let activeCommand = $derived(
		activePlatform === 'powershell'
			? commands.powershell
			: activePlatform === 'bash'
				? commands.bash
				: commands.docker
	);

	async function copySnippet(text: string, key: string, label: string) {
		if (!text) return;
		try {
			await navigator.clipboard.writeText(text);
			copiedKey = key;
			toast.info('Copied', `${label} copied to clipboard`);
			setTimeout(() => {
				if (copiedKey === key) copiedKey = null;
			}, 1800);
		} catch {
			toast.warning('Copy Unavailable', 'Select and copy the snippet manually');
		}
	}
</script>

{#if isOpen}
	<div
		class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 backdrop-blur-sm animate-fade-in"
		role="dialog"
		aria-modal="true"
		aria-labelledby="remote-agent-wizard-title"
		use:focusTrap={{ onClose }}
		data-testid="remote-agent-wizard-modal"
	>
		<div class="relative w-full max-w-2xl bg-surface border border-edge rounded-2xl shadow-2xl overflow-hidden flex flex-col max-h-[92dvh]">
			<!-- Header -->
			<div class="flex items-center justify-between px-5 py-4 border-b border-edge bg-surface-elevated">
				<div class="flex items-center gap-3">
					<div class="w-10 h-10 rounded-xl bg-accent/10 border border-accent/25 flex items-center justify-center text-accent">
						<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M8.684 13.342C8.886 12.938 9 12.482 9 12c0-.482-.114-.938-.316-1.342m0 2.684a3 3 0 110-2.684m0 2.684l6.632 3.316m-6.632-6l6.632-3.316m0 0a3 3 0 105.367-2.684 3 3 0 00-5.367 2.684zm0 9.316a3 3 0 105.368 2.684 3 3 0 00-5.368-2.684z" />
						</svg>
					</div>
					<div>
						<h3 id="remote-agent-wizard-title" class="text-base sm:text-lg font-bold text-ink">
							Add Remote Storage Device (umh-agent)
						</h3>
						<p class="text-xs text-ink-muted">
							Pair another PC, laptop, NAS, or container with a 5-minute Noise/X25519 code
						</p>
					</div>
				</div>
				<button
					type="button"
					class="p-1.5 rounded-lg text-ink-muted hover:text-ink hover:bg-surface-inset transition-colors"
					onclick={onClose}
					aria-label="Close remote device onboarding wizard"
				>
					<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12" />
					</svg>
				</button>
			</div>

			<!-- Body -->
			<div class="p-5 overflow-y-auto space-y-5">
				{#if errorMsg}
					<div class="p-3 rounded-xl border border-status-danger/30 bg-status-danger/10 text-xs text-status-danger">
						{errorMsg}
					</div>
				{/if}

				<!-- Top QR + 5-Minute Code Panel -->
				<div class="grid grid-cols-1 md:grid-cols-[auto_1fr] gap-4 items-center p-4 rounded-2xl bg-surface-inset border border-edge">
					<div class="flex flex-col items-center gap-2">
						{#if renderedQr}
							<div class="p-2.5 bg-white rounded-xl shadow-md inline-flex">
								<svg
									class="w-36 h-36 text-[#090d16]"
									viewBox={`0 0 ${renderedQr.viewBoxSize} ${renderedQr.viewBoxSize}`}
									shape-rendering="crispEdges"
									aria-label="Remote StorageAgent Enrollment QR Code"
								>
									<rect width={renderedQr.viewBoxSize} height={renderedQr.viewBoxSize} fill="#ffffff" />
									<path d={renderedQr.path} fill="#090d16" />
								</svg>
							</div>
						{:else}
							<div class="w-40 h-40 rounded-xl bg-surface-elevated border border-edge flex items-center justify-center text-xs text-ink-muted">
								{isGenerating ? 'Generating QR...' : 'QR Unavailable'}
							</div>
						{/if}
					</div>

					<div class="flex flex-col gap-3 min-w-0">
						<div class="flex flex-wrap items-center justify-between gap-2">
							<span class="text-xs font-semibold uppercase tracking-wider text-ink-muted">
								5-Minute Pairing Code
							</span>
							<Badge variant={remainingSecs < 60 ? 'danger' : 'info'} size="sm">
								Expires in {countdownLabel}
							</Badge>
						</div>

						<div class="flex flex-wrap items-center gap-2">
							<code
								class="text-2xl sm:text-3xl font-extrabold tracking-widest font-mono text-ink bg-surface px-4 py-2 rounded-xl border border-edge select-all"
								data-testid="agent-pair-code"
							>
								{ticket?.pair_code ?? '---- ----'}
							</code>
							<Button
								variant="secondary"
								size="sm"
								disabled={!ticket}
								onclick={() => ticket && void copySnippet(ticket.pair_code, 'code', 'Pairing Code')}
							>
								{copiedKey === 'code' ? 'Copied' : 'Copy Code'}
							</Button>
							<Button
								variant="ghost"
								size="sm"
								loading={isGenerating}
								onclick={() => void issueFreshCode()}
							>
								New Code
							</Button>
						</div>

						{#if ticket}
							<div class="text-[11px] text-ink-muted space-y-0.5 break-all">
								<div>
									Hub URL: <span class="font-mono text-ink">{ticket.hub_endpoint_url}</span>
								</div>
								<div>
									Fingerprint: <span class="font-mono text-accent">{ticket.hub_visual_fingerprint}</span>
								</div>
							</div>
						{/if}

						<div class="w-full h-1.5 rounded-full bg-surface-elevated overflow-hidden">
							<div
								class="h-full bg-accent transition-all duration-1000"
								style={`width: ${Math.min(100, (remainingSecs / 300) * 100)}%`}
							></div>
						</div>
					</div>
				</div>

				<!-- Optional Pre-Fill Customization -->
				<div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
					<Input
						id="agent-watch-dir"
						label="Remote Watch Folder (optional)"
						bind:value={watchDir}
						placeholder={activePlatform === 'powershell' ? 'D:\\Media' : '/mnt/media'}
					/>
					<Input
						id="agent-node-name"
						label="Friendly Device Name (optional)"
						bind:value={nodeName}
						placeholder="LivingRoom-PC or Synology-NAS"
					/>
				</div>

				<label class="inline-flex items-center gap-2 text-xs text-ink-muted cursor-pointer select-none">
					<input
						type="checkbox"
						bind:checked={useTailscaleMtls}
						class="rounded border-edge bg-surface-inset text-accent focus:ring-accent"
					/>
					Prefer Tailscale mTLS MagicDNS identity alongside Noise/X25519 handshake
				</label>

				<!-- 1-Line Copyable Install Commands -->
				<div class="flex flex-col gap-2.5" data-testid="agent-install-commands">
					<div class="flex flex-wrap items-center justify-between gap-2">
						<div class="inline-flex p-1 rounded-xl bg-surface-inset border border-edge text-xs">
							<button
								type="button"
								class="px-3 py-1.5 rounded-lg font-semibold transition-colors {activePlatform === 'powershell' ? 'bg-accent text-accent-ink' : 'text-ink-muted hover:text-ink'}"
								onclick={() => (activePlatform = 'powershell')}
								data-testid="tab-powershell"
							>
								PowerShell (Windows)
							</button>
							<button
								type="button"
								class="px-3 py-1.5 rounded-lg font-semibold transition-colors {activePlatform === 'bash' ? 'bg-accent text-accent-ink' : 'text-ink-muted hover:text-ink'}"
								onclick={() => (activePlatform = 'bash')}
								data-testid="tab-bash"
							>
								Bash (Linux / macOS)
							</button>
							<button
								type="button"
								class="px-3 py-1.5 rounded-lg font-semibold transition-colors {activePlatform === 'docker' ? 'bg-accent text-accent-ink' : 'text-ink-muted hover:text-ink'}"
								onclick={() => (activePlatform = 'docker')}
								data-testid="tab-docker"
							>
								Docker
							</button>
						</div>

						<Button
							variant="primary"
							size="sm"
							disabled={!activeCommand}
							onclick={() => void copySnippet(activeCommand, activePlatform, `${activePlatform} install command`)}
							data-testid="copy-agent-command-btn"
						>
							{copiedKey === activePlatform ? 'Copied Command' : 'Copy 1-Line Command'}
						</Button>
					</div>

					<pre
						class="p-3.5 rounded-xl bg-surface-inset border border-edge text-[11px] font-mono text-ink overflow-x-auto whitespace-pre-wrap break-all select-all"
						aria-label="1-line StorageAgent onboarding command"
						data-testid="agent-command-output"
					>{activeCommand || 'Generating command...'}</pre>
				</div>

				<!-- Connected StorageAgents Live Status -->
				{#if enrolledAgents.length > 0}
					<div class="p-3.5 rounded-xl bg-emerald-500/5 border border-emerald-500/20 flex flex-col gap-2">
						<div class="flex items-center justify-between text-xs">
							<span class="font-semibold text-ink">
								Active Paired Agents ({enrolledAgents.length})
							</span>
							<span class="text-ink-muted">Ed25519 / X25519 verified</span>
						</div>
						<div class="flex flex-wrap gap-2">
							{#each enrolledAgents as ag (ag.agent_device_id)}
								<Badge variant="success" size="sm">
									{ag.agent_name} · {ag.tracked_files} files
								</Badge>
							{/each}
						</div>
					</div>
				{/if}
			</div>
		</div>
	</div>
{/if}
