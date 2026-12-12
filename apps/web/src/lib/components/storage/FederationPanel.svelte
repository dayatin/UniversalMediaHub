<script lang="ts">
	import { auth } from '$lib/stores/auth.svelte';
	import { storage } from '$lib/stores/storage.svelte';
	import { federationApi } from '$lib/api/federation';
	import { toast } from '$lib/stores/toast.svelte';
	import Button from '$lib/components/Button.svelte';
	import Badge from '$lib/components/Badge.svelte';
	import Card from '$lib/components/Card.svelte';
	import Input from '$lib/components/Input.svelte';
	import RemoteAgentWizardModal from './RemoteAgentWizardModal.svelte';

	let isRemoteWizardOpen = $state(false);
	let isEnrollOpen = $state(false);
	let endpointUrl = $state('');
	let pairToken = $state('');
	let nodeName = $state('');
	let isSubmitting = $state(false);
	let syncingNodeId = $state<string | null>(null);
	let revokingNodeId = $state<string | null>(null);

	let inviteJson = $state('');
	let relayTicketJson = $state('');
	let isJoinOpen = $state(false);
	let pasteInviteJson = $state('');
	let isJoining = $state(false);

	$effect(() => {
		if (auth.isAuthenticated) {
			void storage.refreshFederation(auth.isAdmin);
		}
	});

	async function handleEnrollNode(e: Event) {
		e.preventDefault();
		if (!endpointUrl.trim() || !pairToken.trim()) return;
		isSubmitting = true;
		try {
			await storage.enrollFederatedNode({
				endpoint_url: endpointUrl.trim(),
				pair_token: pairToken.trim(),
				node_name: nodeName.trim() || undefined
			});
			endpointUrl = '';
			pairToken = '';
			nodeName = '';
			isEnrollOpen = false;
		} finally {
			isSubmitting = false;
		}
	}

	async function handleSync(nodeId: string) {
		syncingNodeId = nodeId;
		try {
			await storage.syncFederatedNode(nodeId);
		} finally {
			syncingNodeId = null;
		}
	}

	async function handleRevoke(nodeId: string, name: string) {
		if (!confirm(`Unilaterally revoke federation peer "${name}" and remove its remote roots?`)) return;
		revokingNodeId = nodeId;
		try {
			await storage.revokeFederatedNode(nodeId);
		} finally {
			revokingNodeId = null;
		}
	}

	async function handleGenerateInvite() {
		try {
			const res = await federationApi.createInvitation(storage.nodeIdentity?.endpoint_url || undefined);
			inviteJson = res.invite_token_json;
			toast.success('Invitation Created', 'Copy this Ed25519 invitation JSON to a joining StorageNode');
		} catch (err: any) {
			toast.danger('Invitation Failed', err?.message || 'Unable to issue invitation');
		}
	}

	async function handleJoinPrimaryHub(e: Event) {
		e.preventDefault();
		if (!pasteInviteJson.trim()) return;
		isJoining = true;
		try {
			const parsed = JSON.parse(pasteInviteJson.trim());
			await federationApi.joinPrimaryHub(parsed);
			pasteInviteJson = '';
			isJoinOpen = false;
			toast.success('Joined Primary Hub', 'Established Ed25519 read-only trust with Primary Hub');
			await storage.refreshFederation(auth.isAdmin);
		} catch (err: any) {
			toast.danger('Join Failed', err?.message || 'Invalid invitation payload or hub unreachable');
		} finally {
			isJoining = false;
		}
	}

	async function handleMintRelayTicket() {
		try {
			const res = await federationApi.mintRelayTicket();
			relayTicketJson = JSON.stringify(res, null, 2);
			toast.success('Relay Ticket Minted', 'Single-use Ed25519 tunnel ticket ready for umh-cli sync --relay');
		} catch (err: any) {
			toast.danger('Ticket Mint Failed', err?.message || 'Unable to mint relay ticket');
		}
	}

	async function copyText(text: string, label: string) {
		try {
			await navigator.clipboard.writeText(text);
			toast.info('Copied', `${label} copied to clipboard`);
		} catch {
			toast.warning('Copy Unavailable', 'Copy directly from the field');
		}
	}
</script>

<div data-testid="federation-panel">
<Card class="p-5 sm:p-6 border-edge bg-surface flex flex-col gap-4">
	<div class="flex flex-col sm:flex-row sm:items-center justify-between gap-3">
		<div class="flex flex-col gap-1">
			<div class="flex flex-wrap items-center gap-2">
				<h3 class="text-base sm:text-lg font-bold text-ink">
					Multi-Node Storage Federation
				</h3>
				<Badge variant="info" size="sm">Ed25519 Mutual Trust</Badge>
				<Badge variant={storage.federatedNodes.some((n) => n.is_online) ? 'success' : 'neutral'} size="sm">
					{storage.federatedNodes.filter((n) => n.is_online).length} / {storage.federatedNodes.length} Nodes Online
				</Badge>
			</div>
			<p class="text-xs text-ink-muted">
				Mount distributed laptops, desktops, NAS boxes, and remote UMH nodes into one unified library and O(1) HTTP 206 streaming proxy.
			</p>
		</div>

		{#if auth.isAdmin}
			<div class="flex flex-wrap items-center gap-2">
				<Button
					variant="primary"
					size="sm"
					onclick={() => (isRemoteWizardOpen = true)}
					data-testid="federation-add-remote-device-btn"
				>
					+ Add Remote Device
				</Button>
				<Button
					variant="ghost"
					size="sm"
					onclick={() => (isJoinOpen = !isJoinOpen)}
				>
					{isJoinOpen ? 'Hide Join Hub' : 'Join Primary Hub'}
				</Button>
				<Button
					variant="secondary"
					size="sm"
					onclick={handleGenerateInvite}
				>
					Generate Invite
				</Button>
				<Button
					variant="primary"
					size="sm"
					onclick={() => (isEnrollOpen = !isEnrollOpen)}
					data-testid="toggle-enroll-node-btn"
				>
					{isEnrollOpen ? 'Close Connect Form' : '+ Connect Remote Node'}
				</Button>
			</div>
		{/if}
	</div>

	<!-- Local Node Identity & Pair Secret Strip (for enrolling this machine onto a Hub) -->
	{#if storage.nodeIdentity || storage.pairTokenInfo}
		<div class="p-3.5 rounded-xl bg-surface-inset border border-edge flex flex-col md:flex-row md:items-center justify-between gap-3">
			<div class="flex flex-wrap items-center gap-2 text-xs">
				<Badge variant="neutral" size="sm">{storage.nodeIdentity?.node_role ?? 'PrimaryHub'}</Badge>
				<span class="font-semibold text-ink">{storage.nodeIdentity?.node_name ?? 'Local Hub'}</span>
				{#if storage.nodeIdentity?.visual_fingerprint}
					<span class="font-mono text-[11px] text-ink-muted">{storage.nodeIdentity.visual_fingerprint}</span>
				{/if}
			</div>

			{#if auth.isAdmin && storage.pairTokenInfo}
				<div class="flex flex-wrap items-center gap-2 text-xs">
					<span class="text-ink-muted">Node Pair Token:</span>
					<code class="px-2 py-1 rounded bg-surface-elevated border border-edge font-mono text-[11px] text-ink select-all" data-testid="local-pair-token">
						{storage.pairTokenInfo.pair_token}
					</code>
					<Button
						variant="ghost"
						size="sm"
						onclick={() => storage.pairTokenInfo && copyText(storage.pairTokenInfo.pair_token, 'Node Pair Token')}
					>
						Copy
					</Button>
					<Button
						variant="outline"
						size="sm"
						onclick={() => void storage.rotatePairToken()}
					>
						Rotate
					</Button>
				</div>
			{/if}
		</div>
	{/if}

	<!-- Blind Relay Tunnel & Cross-Device Delta Sync Strip -->
	{#if storage.relayStatus}
		<div
			class="p-3.5 rounded-xl bg-surface-inset border border-edge flex flex-col md:flex-row md:items-center justify-between gap-3"
			data-testid="relay-tunnel-strip"
		>
			<div class="flex flex-wrap items-center gap-2 text-xs">
				<Badge
					variant={storage.relayStatus.connected ? 'success' : storage.relayStatus.enabled ? 'warning' : 'neutral'}
					size="sm"
				>
					{storage.relayStatus.connected
						? 'Blind Relay: Connected'
						: storage.relayStatus.enabled
							? 'Blind Relay: Connecting'
							: 'Blind Relay: Direct LAN'}
				</Badge>
				{#if storage.relayStatus.data_addr}
					<span class="font-mono text-[11px] text-ink-muted">
						Data: {storage.relayStatus.data_addr}
					</span>
				{/if}
				{#if storage.relayStatus.enabled}
					<span class="text-[11px] text-ink-muted">
						Tunnels: <strong class="text-ink">{storage.relayStatus.total_tunnels_served}</strong>
					</span>
				{/if}
			</div>

			<div class="flex flex-wrap items-center gap-2">
				<Button
					variant="outline"
					size="sm"
					onclick={() => void handleMintRelayTicket()}
					data-testid="mint-relay-ticket-btn"
				>
					Mint Relay Ticket
				</Button>
			</div>
		</div>
	{/if}

	{#if relayTicketJson}
		<div class="p-3.5 rounded-xl border border-indigo-500/30 bg-indigo-500/5 flex flex-col gap-2">
			<div class="flex items-center justify-between gap-2">
				<span class="text-xs font-semibold text-ink">Single-Use Blind Relay Ticket (JSON)</span>
				<div class="flex items-center gap-2">
					<Button variant="ghost" size="sm" onclick={() => copyText(relayTicketJson, 'Relay Ticket JSON')}>
						Copy Ticket
					</Button>
					<Button variant="ghost" size="sm" onclick={() => (relayTicketJson = '')}>
						Dismiss
					</Button>
				</div>
			</div>
			<textarea
				readonly
				rows="3"
				aria-label="Single-Use Blind Relay Ticket JSON"
				class="w-full p-2 rounded-lg bg-surface-inset border border-edge font-mono text-[11px] text-ink-muted"
			>{relayTicketJson}</textarea>
		</div>
	{/if}

	<!-- Connect Remote StorageNode Form -->
	{#if auth.isAdmin && isEnrollOpen}
		<form
			onsubmit={handleEnrollNode}
			class="p-4 rounded-xl border border-accent/35 bg-accent/5 flex flex-col gap-3"
			data-testid="enroll-node-form"
		>
			<div class="text-xs font-bold text-ink uppercase tracking-wider">
				Enroll Remote UMH StorageNode
			</div>
			<div class="grid grid-cols-1 sm:grid-cols-3 gap-3">
				<Input
					label="Node Endpoint URL"
					bind:value={endpointUrl}
					placeholder="http://192.168.1.50:8081"
					required
				/>
				<Input
					label="Node Pair Token"
					bind:value={pairToken}
					placeholder="umh_node_..."
					required
				/>
				<Input
					label="Friendly Node Name (Optional)"
					bind:value={nodeName}
					placeholder="e.g. Studio NAS"
				/>
			</div>
			<div class="flex items-center justify-end gap-2">
				<Button variant="ghost" size="sm" onclick={() => (isEnrollOpen = false)}>
					Cancel
				</Button>
				<Button variant="primary" size="sm" type="submit" loading={isSubmitting} data-testid="submit-enroll-node-btn">
					Connect & Sync Catalog
				</Button>
			</div>
		</form>
	{/if}

	<!-- Invite JSON Output / StorageNode Join Form -->
	{#if inviteJson}
		<div class="p-3.5 rounded-xl border border-emerald-500/30 bg-emerald-500/5 flex flex-col gap-2">
			<div class="flex items-center justify-between gap-2">
				<span class="text-xs font-semibold text-ink">Signed Hub Invitation Token (JSON)</span>
				<div class="flex items-center gap-2">
					<Button variant="ghost" size="sm" onclick={() => copyText(inviteJson, 'Invitation JSON')}>
						Copy JSON
					</Button>
					<Button variant="ghost" size="sm" onclick={() => (inviteJson = '')}>
						Dismiss
					</Button>
				</div>
			</div>
			<textarea
				readonly
				rows="3"
				aria-label="Signed Hub Invitation Token JSON"
				class="w-full p-2 rounded-lg bg-surface-inset border border-edge font-mono text-[11px] text-ink-muted"
			>{inviteJson}</textarea>
		</div>
	{/if}

	{#if auth.isAdmin && isJoinOpen}
		<form
			onsubmit={handleJoinPrimaryHub}
			class="p-4 rounded-xl border border-edge bg-surface-inset flex flex-col gap-3"
		>
			<div class="text-xs font-bold text-ink">
				Join a Primary Hub (Paste Signed Invitation JSON)
			</div>
			<textarea
				bind:value={pasteInviteJson}
				rows="3"
				placeholder='Paste Primary Hub invitation JSON...'
				aria-label="Paste Primary Hub invitation JSON"
				class="w-full p-2.5 rounded-xl bg-surface-elevated border border-edge font-mono text-xs text-ink focus:outline-none focus:border-accent"
				required
			></textarea>
			<div class="flex items-center justify-end gap-2">
				<Button variant="ghost" size="sm" onclick={() => (isJoinOpen = false)}>Cancel</Button>
				<Button variant="primary" size="sm" type="submit" loading={isJoining}>
					Verify & Join Hub
				</Button>
			</div>
		</form>
	{/if}

	<!-- Paired Remote StorageNodes List -->
	{#if storage.federatedNodes.length === 0}
		<div class="text-xs text-ink-muted py-2">
			No remote StorageNodes paired yet. Start another instance with <code>umh-host --role storagenode --port 8081</code> and connect it above.
		</div>
	{:else}
		<div class="grid grid-cols-1 md:grid-cols-2 gap-3" data-testid="federated-nodes-grid">
			{#each storage.federatedNodes as node (node.node_id)}
				<div
					class="p-4 rounded-xl border border-edge bg-surface-inset flex flex-col justify-between gap-3"
					data-testid="federated-node-card"
				>
					<div class="flex items-start justify-between gap-2">
						<div class="flex flex-col gap-1 min-w-0">
							<div class="flex items-center gap-2">
								<span
									class="w-2.5 h-2.5 rounded-full shrink-0 {node.is_online ? 'bg-emerald-500 animate-pulse' : 'bg-rose-500'}"
									title={node.is_online ? 'Online' : 'Offline'}
								></span>
								<span class="font-bold text-sm text-ink truncate">{node.node_name}</span>
								<Badge variant={node.is_online ? 'success' : 'danger'} size="sm">
									{node.is_online ? 'Online' : 'Offline'}
								</Badge>
							</div>
							<div class="text-[11px] font-mono text-ink-muted truncate" title={node.endpoint_url}>
								{node.endpoint_url || node.visual_fingerprint}
							</div>
						</div>
						<Badge variant="neutral" size="sm">{node.node_role}</Badge>
					</div>

					<div class="flex flex-wrap items-center gap-3 text-[11px] text-ink-muted">
						<span>Roots: <strong class="text-ink">{node.shared_roots_count}</strong></span>
						<span>Media: <strong class="text-ink">{node.media_items_count}</strong></span>
						{#if node.latency_ms != null}
							<span>RTT: <strong class="text-ink">{node.latency_ms} ms</strong></span>
						{/if}
						<span class="font-mono text-[10px]">{node.visual_fingerprint}</span>
					</div>

					{#if node.last_sync_error && !node.is_online}
						<div class="text-[11px] text-amber-700 dark:text-amber-300 truncate" title={node.last_sync_error}>
							Offline: {node.last_sync_error}
						</div>
					{/if}

					{#if auth.isAdmin}
						<div class="flex items-center justify-end gap-2 pt-2 border-t border-edge">
							<Button
								variant="outline"
								size="sm"
								onclick={() => void handleSync(node.node_id)}
								loading={syncingNodeId === node.node_id}
							>
								Sync Now
							</Button>
							<Button
								variant="danger"
								size="sm"
								onclick={() => void handleRevoke(node.node_id, node.node_name)}
								loading={revokingNodeId === node.node_id}
							>
								Revoke
							</Button>
						</div>
					{/if}
				</div>
			{/each}
		</div>
	{/if}

	<!-- Outbound Trusted Hubs (visible on StorageNodes when paired to Hubs) -->
	{#if storage.trustedHubs.length > 0}
		<div class="pt-3 border-t border-edge flex flex-col gap-2">
			<span class="text-xs font-bold text-ink-muted uppercase tracking-wider">
				Trusted Primary Hubs Reading This Node ({storage.trustedHubs.length})
			</span>
			<div class="flex flex-wrap gap-2">
				{#each storage.trustedHubs as hub (hub.hub_id)}
					<div class="px-3 py-1.5 rounded-xl bg-surface-inset border border-edge text-xs flex items-center gap-2">
						<span class="font-semibold text-ink">{hub.hub_name}</span>
						<Badge variant={hub.status === 'revoked' ? 'danger' : 'success'} size="sm">
							{hub.status === 'revoked' ? 'Revoked' : 'Authorized Read-Only'}
						</Badge>
						{#if auth.isAdmin && hub.status !== 'revoked'}
							<button
								type="button"
								onclick={() => void storage.revokeTrustedHub(hub.hub_id)}
								class="text-[11px] text-rose-500 hover:underline font-semibold"
							>
								Revoke
							</button>
						{/if}
					</div>
				{/each}
			</div>
		</div>
	{/if}
</Card>
</div>

<RemoteAgentWizardModal
	isOpen={isRemoteWizardOpen}
	onClose={() => (isRemoteWizardOpen = false)}
	onPaired={() => void storage.refreshFederation(auth.isAdmin)}
/>
