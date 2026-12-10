<script lang="ts">
	import { castStore } from '../../stores/casting.svelte';
	import { playerStore } from '../../stores/player.svelte';
	import {
		CAST_PROTOCOL_META,
		formatCastTime,
		type CastProtocol,
		type CastTarget,
		type RegisterCastTargetRequest
	} from '../../types/casting';
	import Badge from '../Badge.svelte';
	import Button from '../Button.svelte';
	import { focusTrap } from '$lib/actions/focusTrap';

	let showManualForm = $state(false);
	let manualName = $state('');
	let manualHost = $state('');
	let manualPort = $state('');
	let manualProtocol = $state<CastProtocol>('android_tv');
	let manualModel = $state('');

	async function handleAddManual(e: SubmitEvent) {
		e.preventDefault();
		if (!manualName.trim() || !manualHost.trim()) return;

		const parsedPort = manualPort.trim() ? Number(manualPort.trim()) : undefined;
		const req: RegisterCastTargetRequest = {
			name: manualName.trim(),
			host: manualHost.trim(),
			port: parsedPort && Number.isFinite(parsedPort) ? parsedPort : undefined,
			protocol: manualProtocol,
			model: manualModel.trim() || undefined
		};

		const created = await castStore.registerManualTarget(req);
		if (created) {
			manualName = '';
			manualHost = '';
			manualPort = '';
			manualModel = '';
			showManualForm = false;
		}
	}

	async function handleCastCurrentMedia(target: CastTarget) {
		if (!playerStore.mediaId) return;
		await castStore.handoverPlayback({
			target_id: target.id,
			media_id: playerStore.mediaId,
			version_id: playerStore.versionId ?? undefined,
			title: playerStore.title || undefined,
			subtitle: playerStore.subtitle || undefined,
			position_secs: playerStore.currentTime,
			duration_secs: playerStore.duration,
			stream_session_id: playerStore.activeSession?.id,
			auto_play: true
		});
	}

	async function handleReturnToLocalPlayer() {
		const session = castStore.activeCastSession;
		if (!session) return;
		const resumePos = session.position_secs;
		const mediaId = session.media_id;
		const versionId = session.version_id;
		const title = session.title;
		const subtitle = session.subtitle;

		await castStore.stopSession();
		castStore.closePicker();

		if (playerStore.mediaId === mediaId && playerStore.activeSession) {
			playerStore.currentTime = resumePos;
			playerStore.status = 'playing';
		} else {
			await playerStore.loadAndPlay(mediaId, versionId, title, subtitle);
			playerStore.currentTime = resumePos;
		}
	}

	function protocolLabel(protocol: CastProtocol): string {
		return CAST_PROTOCOL_META[protocol]?.label ?? protocol;
	}

	function protocolBadge(protocol: CastProtocol): string {
		return CAST_PROTOCOL_META[protocol]?.badge ?? protocol;
	}
</script>

{#if castStore.isPickerOpen}
	<div
		class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 backdrop-blur-sm animate-fade-in"
		role="dialog"
		aria-modal="true"
		aria-labelledby="cast-picker-title"
		use:focusTrap={{ onClose: () => castStore.openPicker(false) }}
	>
		<div
			class="relative w-full max-w-xl bg-surface border border-edge rounded-2xl shadow-2xl p-4 sm:p-6 overflow-hidden flex flex-col max-h-[90dvh]"
		>
			<!-- Modal Header -->
			<div class="flex items-center justify-between pb-4 border-b border-edge gap-3">
				<div class="flex items-center gap-3 min-w-0">
					<div class="w-10 h-10 rounded-xl bg-accent/10 border border-accent/25 flex items-center justify-center text-accent shrink-0">
						<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M2 16.1A5 5 0 015.9 20M2 12.05A9 9 0 019.95 20M2 8V6a2 2 0 012-2h16a2 2 0 012 2v12a2 2 0 01-2 2h-6" />
						</svg>
					</div>
					<div class="min-w-0">
						<h2 id="cast-picker-title" class="text-lg font-bold text-ink truncate">
							Cast to TV / Receiver
						</h2>
						<p class="text-xs text-ink-muted truncate">
							LAN discovery, instant playback handover &amp; synced WebSocket remote controls
						</p>
					</div>
				</div>
				<button
					type="button"
					onclick={() => castStore.closePicker()}
					aria-label="Close cast target picker"
					class="p-1.5 rounded-lg text-ink-muted hover:text-ink hover:bg-surface-elevated transition-colors shrink-0"
				>
					<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12" />
					</svg>
				</button>
			</div>

			<!-- Body -->
			<div class="py-4 overflow-y-auto space-y-4 flex-1">
				<!-- Active Remote Cast Session Controller -->
				{#if castStore.activeCastSession && castStore.activeCastSession.playback_state !== 'Stopped'}
					{@const sess = castStore.activeCastSession}
					<div class="p-4 rounded-xl bg-accent/10 border border-accent/35 space-y-3">
						<div class="flex items-start justify-between gap-3">
							<div class="min-w-0">
								<div class="flex items-center gap-2 flex-wrap">
									<Badge variant={sess.playback_state === 'Playing' ? 'success' : 'warning'}>
										{sess.playback_state}
									</Badge>
									<span class="text-sm font-bold text-ink truncate">{sess.target_name}</span>
									<span class="text-[11px] font-mono text-ink-muted">{sess.transport_status}</span>
								</div>
								<p class="text-xs font-medium text-ink-secondary mt-1 truncate">
									{sess.title}{sess.subtitle ? ` · ${sess.subtitle}` : ''}
								</p>
							</div>
							<div class="flex items-center gap-1.5 shrink-0">
								<Button size="sm" variant="secondary" onclick={() => void handleReturnToLocalPlayer()}>
									Resume Here
								</Button>
								<Button size="sm" variant="danger" onclick={() => void castStore.stopSession()}>
									Stop
								</Button>
							</div>
						</div>

						<!-- Remote Scrubber -->
						<div class="space-y-1">
							<input
								type="range"
								min="0"
								max={sess.duration_secs > 0 ? sess.duration_secs : Math.max(sess.position_secs, 100)}
								step="1"
								value={sess.position_secs}
								onchange={(e) => void castStore.seekTo(Number((e.currentTarget as HTMLInputElement).value))}
								aria-label="Remote cast playback position"
								class="w-full h-1.5 rounded-lg bg-surface-inset accent-accent cursor-pointer"
							/>
							<div class="flex items-center justify-between text-[11px] font-mono text-ink-muted">
								<span>{formatCastTime(sess.position_secs)}</span>
								<span>{formatCastTime(sess.duration_secs)}</span>
							</div>
						</div>

						<!-- Transport & Volume Controls -->
						<div class="flex flex-wrap items-center justify-between gap-3 pt-1">
							<div class="flex items-center gap-1.5">
								<Button size="sm" variant="secondary" onclick={() => void castStore.skipBy(-15)}>
									-15s
								</Button>
								<Button size="sm" variant="primary" onclick={() => void castStore.togglePlayPause()}>
									{sess.playback_state === 'Playing' ? 'Pause' : 'Play'}
								</Button>
								<Button size="sm" variant="secondary" onclick={() => void castStore.skipBy(15)}>
									+15s
								</Button>
							</div>
							<div class="flex items-center gap-2">
								<button
									type="button"
									onclick={() => void castStore.toggleMute()}
									aria-label={sess.is_muted ? 'Unmute remote target' : 'Mute remote target'}
									class="px-2 py-1 rounded-lg text-xs font-medium bg-surface border border-edge text-ink-secondary hover:text-ink"
								>
									{sess.is_muted ? 'Muted' : `${Math.round(sess.volume * 100)}%`}
								</button>
								<input
									type="range"
									min="0"
									max="1"
									step="0.05"
									value={sess.is_muted ? 0 : sess.volume}
									onchange={(e) => void castStore.setVolume(Number((e.currentTarget as HTMLInputElement).value))}
									aria-label="Remote cast volume"
									class="w-24 h-1.5 rounded-lg bg-surface-inset accent-accent cursor-pointer"
								/>
							</div>
						</div>
					</div>
				{:else if castStore.selectedTarget}
					<!-- Selected Target Ready Banner -->
					<div class="p-3 rounded-xl bg-accent/10 border border-accent/30 flex flex-wrap items-center justify-between gap-3">
						<div class="min-w-0">
							<div class="flex items-center gap-2">
								<Badge variant="success">Selected</Badge>
								<span class="text-sm font-semibold text-ink truncate">{castStore.selectedTarget.name}</span>
							</div>
							<p class="text-xs text-ink-secondary mt-0.5 truncate">
								{protocolLabel(castStore.selectedTarget.protocol as CastProtocol)} · {castStore.selectedTarget.host}:{castStore.selectedTarget.port}
							</p>
						</div>
						<div class="flex items-center gap-2">
							{#if playerStore.mediaId}
								<Button
									size="sm"
									variant="primary"
									loading={castStore.isHandingOver}
									onclick={() => castStore.selectedTarget && void handleCastCurrentMedia(castStore.selectedTarget)}
								>
									Cast Playing Video
								</Button>
							{/if}
							<Button size="sm" variant="secondary" onclick={() => castStore.selectTarget(null)}>
								Disconnect
							</Button>
						</div>
					</div>
				{/if}

				<!-- Scan Controls Row -->
				<div class="flex flex-wrap items-center justify-between gap-2">
					<div class="text-xs text-ink-muted">
						{#if castStore.isScanning}
							Scanning local network via SSDP &amp; mDNS...
						{:else if castStore.lastScanDurationMs !== null}
							Last scan: {castStore.lastScanDurationMs} ms · {castStore.targets.length} target(s)
						{:else}
							Ready to scan LAN receivers
						{/if}
					</div>
					<div class="flex items-center gap-2">
						<Button
							size="sm"
							variant="secondary"
							onclick={() => (showManualForm = !showManualForm)}
						>
							{showManualForm ? 'Hide Manual Form' : '+ Add TV IP'}
						</Button>
						<Button
							size="sm"
							variant="primary"
							loading={castStore.isScanning}
							onclick={() => void castStore.scanLan()}
						>
							{castStore.isScanning ? 'Scanning...' : 'Scan LAN'}
						</Button>
					</div>
				</div>

				{#if castStore.error}
					<div class="p-3 rounded-xl bg-rose-500/10 border border-rose-500/30 text-xs text-rose-400">
						{castStore.error}
					</div>
				{/if}

				<!-- Manual Registration Form -->
				{#if showManualForm}
					<form
						onsubmit={handleAddManual}
						class="p-4 rounded-xl bg-surface-elevated border border-edge space-y-3"
					>
						<h3 class="text-xs font-semibold uppercase tracking-wider text-ink-muted">
							Add TV or Cast Receiver Manually
						</h3>
						<div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
							<label class="block space-y-1">
								<span class="text-xs font-medium text-ink-secondary">Device Name</span>
								<input
									type="text"
									required
									bind:value={manualName}
									placeholder="Living Room Google TV"
									class="w-full px-3 py-1.5 rounded-lg bg-surface border border-edge text-sm text-ink focus:outline-none focus:ring-2 focus:ring-accent"
								/>
							</label>
							<label class="block space-y-1">
								<span class="text-xs font-medium text-ink-secondary">Protocol</span>
								<select
									bind:value={manualProtocol}
									class="w-full px-3 py-1.5 rounded-lg bg-surface border border-edge text-sm text-ink focus:outline-none focus:ring-2 focus:ring-accent"
								>
									<option value="android_tv">Android TV / Google TV</option>
									<option value="chromecast">Chromecast</option>
									<option value="dlna">DLNA / Smart TV</option>
									<option value="airplay">AirPlay</option>
									<option value="umh_receiver">UMH Receiver</option>
								</select>
							</label>
							<label class="block space-y-1">
								<span class="text-xs font-medium text-ink-secondary">LAN IP / Hostname</span>
								<input
									type="text"
									required
									bind:value={manualHost}
									placeholder="192.168.1.90"
									class="w-full px-3 py-1.5 rounded-lg bg-surface border border-edge text-sm text-ink font-mono focus:outline-none focus:ring-2 focus:ring-accent"
								/>
							</label>
							<label class="block space-y-1">
								<span class="text-xs font-medium text-ink-secondary">Port (optional)</span>
								<input
									type="number"
									min="1"
									max="65535"
									bind:value={manualPort}
									placeholder={String(CAST_PROTOCOL_META[manualProtocol].defaultPort)}
									class="w-full px-3 py-1.5 rounded-lg bg-surface border border-edge text-sm text-ink font-mono focus:outline-none focus:ring-2 focus:ring-accent"
								/>
							</label>
						</div>
						<label class="block space-y-1">
							<span class="text-xs font-medium text-ink-secondary">Model (optional)</span>
							<input
								type="text"
								bind:value={manualModel}
								placeholder="Sony BRAVIA 4K / Chromecast Ultra"
								class="w-full px-3 py-1.5 rounded-lg bg-surface border border-edge text-sm text-ink focus:outline-none focus:ring-2 focus:ring-accent"
							/>
						</label>
						<div class="flex justify-end gap-2 pt-1">
							<Button size="sm" variant="secondary" type="button" onclick={() => (showManualForm = false)}>
								Cancel
							</Button>
							<Button size="sm" variant="primary" type="submit" loading={castStore.isRegistering}>
								Save Target
							</Button>
						</div>
					</form>
				{/if}

				<!-- Discovered / Registered Targets List -->
				{#if castStore.targets.length === 0}
					<div class="p-6 rounded-xl bg-surface-elevated border border-edge text-center space-y-2">
						<p class="text-sm font-medium text-ink">No Cast or Smart TV targets discovered yet</p>
						<p class="text-xs text-ink-muted max-w-md mx-auto">
							Ensure your Smart TV, Chromecast, or Google TV is on the same LAN, or click
							<strong class="text-ink-secondary">+ Add TV IP</strong> to register a receiver manually.
						</p>
					</div>
				{:else}
					<div class="space-y-2">
						{#each castStore.targets as target (target.id)}
							{@const isSelected = castStore.selectedTargetId === target.id}
							<div
								class="p-3 rounded-xl border transition-colors flex items-center justify-between gap-3 {isSelected
									? 'bg-accent/10 border-accent/40'
									: 'bg-surface-elevated border-edge hover:border-ink-muted/40'}"
							>
								<div class="min-w-0 flex-1">
									<div class="flex items-center gap-2 flex-wrap">
										<span class="w-2 h-2 rounded-full {target.is_online ? 'bg-emerald-400' : 'bg-ink-muted'} shrink-0"></span>
										<span class="text-sm font-semibold text-ink truncate">{target.name}</span>
										<Badge variant={isSelected ? 'success' : 'neutral'}>
											{protocolBadge(target.protocol)}
										</Badge>
										<span class="text-[11px] uppercase tracking-wider px-1.5 py-0.5 rounded bg-surface-inset text-ink-muted border border-edge">
											{target.discovery_source}
										</span>
									</div>
									<p class="text-xs text-ink-muted mt-1 truncate font-mono">
										{target.host}:{target.port}
										{#if target.model}
											· <span class="font-sans text-ink-secondary">{target.model}</span>
										{/if}
									</p>
								</div>
								<div class="flex items-center gap-1.5 shrink-0">
									{#if playerStore.mediaId}
										<Button
											size="sm"
											variant="primary"
											loading={castStore.isHandingOver}
											onclick={() => void handleCastCurrentMedia(target)}
										>
											Cast Here
										</Button>
									{/if}
									<Button
										size="sm"
										variant={isSelected ? 'secondary' : playerStore.mediaId ? 'secondary' : 'primary'}
										onclick={() => castStore.selectTarget(isSelected ? null : target.id)}
									>
										{isSelected ? 'Selected' : 'Select'}
									</Button>
									<button
										type="button"
										onclick={() => void castStore.removeTarget(target.id)}
										aria-label={`Remove ${target.name}`}
										title="Remove target"
										class="p-1.5 rounded-lg text-ink-muted hover:text-rose-400 hover:bg-surface-inset transition-colors"
									>
										<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
											<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M19 7l-.867 12.142A2 2 0 0116.138 21H7.862a2 2 0 01-1.995-1.858L5 7m5 4v6m4-6v6m1-10V4a1 1 0 00-1-1h-4a1 1 0 00-1 1v3M4 7h16" />
										</svg>
									</button>
								</div>
							</div>
						{/each}
					</div>
				{/if}
			</div>

			<!-- Footer -->
			<div class="pt-3 border-t border-edge flex items-center justify-between text-[11px] text-ink-muted">
				<span>Protocols: SSDP/DLNA · DIAL · mDNS Cast · AirPlay · UMH · WS Sync</span>
				<button type="button" onclick={() => castStore.closePicker()} class="text-accent hover:underline font-medium">
					Done
				</button>
			</div>
		</div>
	</div>
{/if}
