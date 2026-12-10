<script lang="ts">
	import { pairingStore } from '../../stores/pairing.svelte';
	import Button from '../Button.svelte';
	import Badge from '../Badge.svelte';
	import { focusTrap } from '$lib/actions/focusTrap';
	import type { DeviceRole } from '../../types/pairing';

	let shortCodeValue = $state<string>('');
	let selectedRole = $state<DeviceRole>('MediaConsumer');

	function formatRemainingTime(secs: number): string {
		const m = Math.floor(secs / 60);
		const s = secs % 60;
		return `${m.toString().padStart(2, '0')}:${s.toString().padStart(2, '0')}`;
	}

	function handleCodeInput(e: Event) {
		const input = e.target as HTMLInputElement;
		let val = input.value.toUpperCase().replace(/[^A-Z0-9]/g, '');
		if (val.length > 8) val = val.slice(0, 8);
		if (val.length > 4) {
			val = `${val.slice(0, 4)}-${val.slice(4)}`;
		}
		shortCodeValue = val;
	}

	function copyToClipboard(text: string) {
		if (typeof navigator !== 'undefined' && navigator.clipboard) {
			void navigator.clipboard.writeText(text);
		}
	}
</script>

{#if pairingStore.isPairingModalOpen}
	<div
		class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 backdrop-blur-sm animate-fade-in"
		role="dialog"
		aria-modal="true"
		aria-labelledby="pairing-modal-title"
		use:focusTrap={{ onClose: () => pairingStore.closeModal() }}
	>
		<div
			class="relative w-full max-w-xl bg-surface border border-edge rounded-2xl shadow-2xl p-4 sm:p-6 overflow-hidden flex flex-col max-h-[90dvh]"
		>
			<!-- Header -->
			<div class="flex items-center justify-between pb-4 border-b border-edge">
				<div class="flex items-center space-x-3">
					<div class="w-10 h-10 rounded-xl bg-accent/10 border border-accent/25 flex items-center justify-center text-accent">
						<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 4v1m6 11h2m-6 0h-2v4m0-11v3m0 0h.01M12 12h4.01M16 20h4M4 12h4m12 0h.01M5 8h2a1 1 0 001-1V5a1 1 0 00-1-1H5a1 1 0 00-1 1v2a1 1 0 001 1zm12 0h2a1 1 0 001-1V5a1 1 0 00-1-1h-2a1 1 0 00-1 1v2a1 1 0 001 1zM5 20h2a1 1 0 001-1v-2a1 1 0 00-1-1H5a1 1 0 00-1 1v2a1 1 0 001 1z" />
						</svg>
					</div>
					<div>
						<h2 id="pairing-modal-title" class="text-lg font-bold text-ink">
							Zero-Trust Device Pairing
						</h2>
						<p class="text-xs text-ink-muted">
							Cryptographic ECDH pairing, QR code onboarding &amp; enrolled devices
						</p>
					</div>
				</div>
				<button
					type="button"
					class="text-ink-muted hover:text-ink p-1.5 rounded-lg hover:bg-surface-elevated transition-colors"
					onclick={() => pairingStore.closeModal()}
					aria-label="Close modal"
				>
					<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12" />
					</svg>
				</button>
			</div>

			<!-- Navigation Tabs -->
			<div class="flex items-center space-x-2 pt-4 pb-2 border-b border-edge">
				<button
					type="button"
					class="px-3 py-1.5 rounded-lg text-xs font-semibold transition-all {pairingStore.activeTab === 'qr' ? 'bg-accent text-accent-ink' : 'text-ink-muted hover:text-ink'}"
					onclick={() => { pairingStore.activeTab = 'qr'; }}
				>
					Pair New Device
				</button>
				<button
					type="button"
					class="px-3 py-1.5 rounded-lg text-xs font-semibold transition-all {pairingStore.activeTab === 'code' ? 'bg-accent text-accent-ink' : 'text-ink-muted hover:text-ink'}"
					onclick={() => { pairingStore.activeTab = 'code'; }}
				>
					Enter Short-Code
				</button>
				<button
					type="button"
					class="px-3 py-1.5 rounded-lg text-xs font-semibold transition-all {pairingStore.activeTab === 'devices' ? 'bg-accent text-accent-ink' : 'text-ink-muted hover:text-ink'}"
					onclick={() => { pairingStore.activeTab = 'devices'; void pairingStore.listDevices(); }}
				>
					Enrolled Devices ({pairingStore.enrolledDevices.length})
				</button>
			</div>

			<!-- Tab 1: QR & Short-Code Display -->
			{#if pairingStore.activeTab === 'qr'}
				<div class="py-6 flex flex-col items-center text-center space-y-4 overflow-y-auto">
					{#if pairingStore.activeChallenge}
						{@const ch = pairingStore.activeChallenge}

						<!-- SVG Stylized QR Code Matrix Graphic -->
						<div class="relative p-4 bg-white rounded-2xl shadow-xl flex items-center justify-center">
							<svg class="w-44 h-44" viewBox="0 0 100 100" fill="currentColor">
								<!-- Finder Pattern Top-Left -->
								<rect x="5" y="5" width="26" height="26" rx="4" fill="#090d16" />
								<rect x="9" y="9" width="18" height="18" rx="2" fill="white" />
								<rect x="13" y="13" width="10" height="10" rx="2" fill="#090d16" />

								<!-- Finder Pattern Top-Right -->
								<rect x="69" y="5" width="26" height="26" rx="4" fill="#090d16" />
								<rect x="73" y="9" width="18" height="18" rx="2" fill="white" />
								<rect x="77" y="13" width="10" height="10" rx="2" fill="#090d16" />

								<!-- Finder Pattern Bottom-Left -->
								<rect x="5" y="69" width="26" height="26" rx="4" fill="#090d16" />
								<rect x="9" y="73" width="18" height="18" rx="2" fill="white" />
								<rect x="13" y="77" width="10" height="10" rx="2" fill="#090d16" />

								<!-- Data Bits Simulation -->
								<rect x="36" y="8" width="6" height="6" fill="#090d16" />
								<rect x="46" y="8" width="6" height="6" fill="#090d16" />
								<rect x="56" y="8" width="6" height="6" fill="#090d16" />
								<rect x="36" y="18" width="6" height="6" fill="#090d16" />
								<rect x="46" y="24" width="6" height="6" fill="#090d16" />
								<rect x="56" y="18" width="6" height="6" fill="#090d16" />
								<rect x="8" y="36" width="6" height="6" fill="#090d16" />
								<rect x="18" y="46" width="6" height="6" fill="#090d16" />
								<rect x="8" y="56" width="6" height="6" fill="#090d16" />
								<rect x="36" y="36" width="6" height="6" fill="#090d16" />
								<rect x="46" y="46" width="8" height="8" rx="2" fill="#2563eb" />
								<rect x="58" y="36" width="6" height="6" fill="#090d16" />
								<rect x="68" y="46" width="6" height="6" fill="#090d16" />
								<rect x="78" y="36" width="6" height="6" fill="#090d16" />
								<rect x="88" y="46" width="6" height="6" fill="#090d16" />
								<rect x="36" y="68" width="6" height="6" fill="#090d16" />
								<rect x="48" y="76" width="6" height="6" fill="#090d16" />
								<rect x="60" y="68" width="6" height="6" fill="#090d16" />
								<rect x="72" y="76" width="6" height="6" fill="#090d16" />
								<rect x="84" y="84" width="6" height="6" fill="#090d16" />
							</svg>
						</div>

						<!-- 8-Character Short Code -->
						<div class="space-y-1">
							<div class="text-xs text-ink-muted">Or enter 8-character pairing code:</div>
							<div class="flex items-center justify-center space-x-2">
								<span class="text-3xl font-extrabold tracking-widest font-mono text-ink bg-surface-inset px-4 py-2 rounded-xl border border-edge">
									{ch.short_code}
								</span>
								<Button variant="secondary" size="sm" onclick={() => copyToClipboard(ch.short_code)}>
									Copy
								</Button>
							</div>
						</div>

						<!-- Visual Fingerprint -->
						<div class="flex items-center space-x-2 text-xs">
							<span class="text-ink-muted">Device Fingerprint:</span>
							<span class="px-2 py-0.5 rounded font-mono font-bold bg-surface-inset text-accent border border-edge">
								{ch.device_fingerprint}
							</span>
						</div>

						<!-- Countdown Timer & Status -->
						<div class="w-full max-w-xs space-y-2 pt-2">
							<div class="flex justify-between text-xs text-ink-muted font-medium">
								<span>Expires in:</span>
								<span class="font-mono {pairingStore.countdownSecs < 60 ? 'text-status-danger font-bold' : 'text-accent'}">
									{formatRemainingTime(pairingStore.countdownSecs)}
								</span>
							</div>
							<div class="w-full h-1.5 bg-surface-elevated rounded-full overflow-hidden">
								<div
									class="h-full bg-accent transition-all duration-1000"
									style="width: {(pairingStore.countdownSecs / 300) * 100}%"
								></div>
							</div>
							<div class="flex justify-center pt-1">
								<Badge variant={pairingStore.challengeState === 'Approved' ? 'success' : pairingStore.challengeState === 'Expired' ? 'danger' : 'warning'}>
									{pairingStore.challengeState === 'PendingApproval' ? 'Waiting for Approval...' : pairingStore.challengeState}
								</Badge>
							</div>
						</div>

						<div class="pt-2">
							<Button variant="ghost" size="sm" onclick={() => void pairingStore.startNewChallenge()}>
								Generate New Pairing Code
							</Button>
						</div>
					{:else}
						<div class="py-12 space-y-3">
							<p class="text-sm text-ink-muted">No active pairing challenge.</p>
							<Button variant="primary" onclick={() => void pairingStore.startNewChallenge()}>
								Start Pairing Challenge
							</Button>
						</div>
					{/if}
				</div>

			<!-- Tab 2: Enter Short-Code (Verification & Enrollment) -->
			{:else if pairingStore.activeTab === 'code'}
				<div class="py-6 space-y-5 overflow-y-auto">
					<div class="space-y-1">
						<label for="pairing-code-input" class="block text-xs font-semibold text-ink-secondary">
							Enter 8-Character Pairing Code (XXXX-XXXX)
						</label>
						<p class="text-xs text-ink-muted">
							Enter the code shown on the TV, mobile device, or remote storage node to authorize access.
						</p>
					</div>

					<div class="flex items-center space-x-3">
						<input
							id="pairing-code-input"
							type="text"
							maxlength="9"
							value={shortCodeValue}
							oninput={handleCodeInput}
							placeholder="XXXX-XXXX"
							class="w-48 px-4 py-2 bg-surface-inset border border-edge rounded-xl text-lg font-mono font-bold tracking-widest text-ink text-center focus:outline-none focus:border-accent"
						/>
						<Button
							variant="primary"
							disabled={shortCodeValue.replace('-', '').length !== 8}
							loading={pairingStore.isVerifying}
							onclick={() => void pairingStore.verifyCode(shortCodeValue)}
						>
							Verify Code
						</Button>
					</div>

					{#if pairingStore.verifiedChallenge}
						{@const v = pairingStore.verifiedChallenge}
						<div class="p-4 rounded-xl bg-surface-elevated border border-edge space-y-3 animate-fade-in">
							<div class="flex items-center justify-between">
								<span class="text-xs font-semibold text-status-success flex items-center space-x-1.5">
									<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
										<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M5 13l4 4L19 7" />
									</svg>
									<span>Verified Pairing Candidate</span>
								</span>
								<Badge variant="info">{v.requested_role}</Badge>
							</div>

							<div class="grid grid-cols-2 gap-2 text-xs">
								<div>
									<span class="text-ink-muted">Device Name:</span>
									<div class="font-bold text-ink mt-0.5">{v.device_name}</div>
								</div>
								<div>
									<span class="text-ink-muted">Fingerprint:</span>
									<div class="font-mono text-accent mt-0.5">{v.device_fingerprint}</div>
								</div>
							</div>

							<div class="space-y-1 pt-2 border-t border-edge">
								<label for="assign-role-select" class="block text-xs text-ink-muted">Assigned Role</label>
								<select
									id="assign-role-select"
									bind:value={selectedRole}
									class="w-full px-3 py-1.5 bg-surface border border-edge rounded-lg text-xs text-ink focus:outline-none focus:border-accent"
								>
									<option value="MediaConsumer">Media Consumer (Streaming client)</option>
									<option value="StorageNode">Storage Node (External disk contributor)</option>
									<option value="EdgeRelay">Edge Relay (Blind traffic forwarder)</option>
									<option value="AdminClient">Admin Client (Management access)</option>
								</select>
							</div>

							<div class="flex justify-end pt-2">
								<Button
									variant="primary"
									loading={pairingStore.isApproving}
									onclick={() => void pairingStore.approveVerifiedChallenge(selectedRole)}
								>
									Approve & Enroll Device
								</Button>
							</div>
						</div>
					{/if}
				</div>

			<!-- Tab 3: Enrolled Devices List -->
			{:else if pairingStore.activeTab === 'devices'}
				<div class="py-4 space-y-3 overflow-y-auto max-h-[460px]">
					{#if pairingStore.enrolledDevices.length > 0}
						<div class="space-y-2">
							{#each pairingStore.enrolledDevices as dev}
								<div class="flex items-center justify-between p-3 rounded-xl bg-surface-elevated border border-edge hover:border-edge-strong transition-colors">
									<div class="space-y-0.5">
										<div class="flex items-center space-x-2">
											<span class="font-bold text-sm text-ink">{dev.device_name}</span>
											<Badge variant={dev.role === 'AdminClient' ? 'danger' : dev.role === 'StorageNode' ? 'warning' : 'info'}>
												{dev.role}
											</Badge>
										</div>
										<div class="text-[11px] font-mono text-ink-muted">
											{dev.visual_fingerprint}
										</div>
										<div class="text-[10px] text-ink-muted">
											Enrolled {new Date(dev.enrolled_at_epoch_secs * 1000).toLocaleDateString()}
										</div>
									</div>

									<div>
										<Button
											variant="danger"
											size="sm"
											loading={pairingStore.isRevoking === dev.device_id}
											onclick={() => void pairingStore.revoke(dev.device_id)}
										>
											Revoke
										</Button>
									</div>
								</div>
							{/each}
						</div>
					{:else}
						<div class="text-center py-12 text-ink-muted text-xs">
							No enrolled devices found. Pair a mobile, desktop, or TV client to get started.
						</div>
					{/if}
				</div>
			{/if}

			<!-- Footer -->
			<div class="flex items-center justify-end pt-4 border-t border-edge">
				<Button variant="ghost" onclick={() => pairingStore.closeModal()}>
					Close
				</Button>
			</div>
		</div>
	</div>
{/if}
