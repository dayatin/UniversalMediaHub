/**
 * Reactive Svelte 5 store for Device Pairing, QR protocol, and Enrolled Devices (`FR-IAM-001`..`006`).
 */

import { pairingApi } from '../api/pairing';
import { toast } from './toast.svelte';
import type {
	PairingChallengeResponse,
	EnrolledDevice,
	DeviceRole,
	VerifyCodeResponse,
	QuickConnectCreateResponse
} from '../types/pairing';

export class PairingStore {
	activeChallenge = $state<PairingChallengeResponse | null>(null);
	quickConnect = $state<QuickConnectCreateResponse | null>(null);
	quickConnectCountdownSecs = $state<number>(300);
	quickConnectMode = $state<'quick' | 'challenge'>('quick');
	isGeneratingQuickConnect = $state<boolean>(false);
	countdownSecs = $state<number>(300);
	challengeState = $state<string>('idle');
	enrolledDevices = $state<EnrolledDevice[]>([]);
	isPolling = $state<boolean>(false);
	isPairingModalOpen = $state<boolean>(false);
	activeTab = $state<'qr' | 'code' | 'devices'>('qr');
	shortCodeInput = $state<string>('');
	verifiedChallenge = $state<VerifyCodeResponse | null>(null);
	isVerifying = $state<boolean>(false);
	isApproving = $state<boolean>(false);
	isRevoking = $state<string | null>(null);

	private pollTimer: ReturnType<typeof setInterval> | null = null;
	private countdownTimer: ReturnType<typeof setInterval> | null = null;
	private quickConnectTimer: ReturnType<typeof setInterval> | null = null;

	/**
	 * Generates a single-use 5-minute Quick-Connect code & `umh://connect?...` QR link.
	 */
	async generateQuickConnect(): Promise<void> {
		if (this.quickConnectTimer) {
			clearInterval(this.quickConnectTimer);
			this.quickConnectTimer = null;
		}
		this.isGeneratingQuickConnect = true;
		try {
			const res = await pairingApi.createQuickConnect();
			this.quickConnect = res;
			this.quickConnectMode = 'quick';
			this.quickConnectCountdownSecs = res.remaining_secs || 300;
			this.quickConnectTimer = setInterval(() => {
				if (this.quickConnectCountdownSecs > 0) {
					this.quickConnectCountdownSecs--;
				} else if (this.quickConnectTimer) {
					clearInterval(this.quickConnectTimer);
					this.quickConnectTimer = null;
				}
			}, 1000);
		} catch {
			// Fall back to unauthenticated challenge mode if signed out
			this.quickConnectMode = 'challenge';
			if (!this.activeChallenge) {
				await this.startNewChallenge();
			}
		} finally {
			this.isGeneratingQuickConnect = false;
		}
	}

	/**
	 * Generates a mock 32-byte (64-char hex) public key for client pairing registration.
	 */
	private generateRandomHexKey(): string {
		const bytes = new Uint8Array(32);
		if (typeof window !== 'undefined' && window.crypto) {
			window.crypto.getRandomValues(bytes);
		} else {
			for (let i = 0; i < 32; i++) bytes[i] = Math.floor(Math.random() * 256);
		}
		return Array.from(bytes)
			.map((b) => b.toString(16).padStart(2, '0'))
			.join('');
	}

	/**
	 * Initiates a new zero-trust pairing challenge (`FR-IAM-005`).
	 */
	async startNewChallenge(
		deviceName = 'Web Client',
		role: DeviceRole = 'MediaConsumer'
	): Promise<void> {
		this.stopChallengeTimers();
		this.challengeState = 'PendingApproval';

		try {
			const signingHex = this.generateRandomHexKey();
			const agreementHex = this.generateRandomHexKey();

			const res = await pairingApi.initiatePairingChallenge({
				device_signing_public: signingHex,
				device_agreement_public: agreementHex,
				device_name: deviceName,
				requested_role: role
			});

			this.activeChallenge = res;
			this.countdownSecs = res.remaining_secs || 300;

			// Start countdown timer
			this.countdownTimer = setInterval(() => {
				if (this.countdownSecs > 0) {
					this.countdownSecs--;
				} else {
					this.challengeState = 'Expired';
					this.stopChallengeTimers();
				}
			}, 1000);

			// Start polling loop
			this.isPolling = true;
			this.pollTimer = setInterval(() => {
				void this.pollStatus();
			}, 2000);
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			this.challengeState = 'idle';
			toast.error('Pairing Error: ' + msg);
		}
	}

	/**
	 * Polls active challenge state from host.
	 */
	async pollStatus(): Promise<void> {
		if (!this.activeChallenge) return;

		try {
			const status = await pairingApi.pollChallengeStatus(this.activeChallenge.challenge_id);
			this.challengeState = status.state;

			if (status.is_approved) {
				this.stopChallengeTimers();
				toast.success(
					'Device Paired!',
					`Approved pairing challenge for ${this.activeChallenge.device_fingerprint}`
				);
				await this.listDevices();
			} else if (status.state === 'Rejected' || status.state === 'Expired' || status.state === 'MaxAttemptsExceeded') {
				this.stopChallengeTimers();
				if (status.state === 'Rejected') toast.warning('Pairing Rejected', 'Admin rejected pairing challenge');
				if (status.state === 'Expired') toast.info('Pairing Expired', '5-minute pairing TTL elapsed');
			}
		} catch {
			// Transient poll failure
		}
	}

	stopChallengeTimers(): void {
		if (this.pollTimer) {
			clearInterval(this.pollTimer);
			this.pollTimer = null;
		}
		if (this.countdownTimer) {
			clearInterval(this.countdownTimer);
			this.countdownTimer = null;
		}
		if (this.quickConnectTimer) {
			clearInterval(this.quickConnectTimer);
			this.quickConnectTimer = null;
		}
		this.isPolling = false;
	}

	/**
	 * Verifies an 8-character `XXXX-XXXX` short-code.
	 */
	async verifyCode(code: string): Promise<void> {
		this.isVerifying = true;
		this.verifiedChallenge = null;
		try {
			const res = await pairingApi.verifyShortCode(code);
			this.verifiedChallenge = res;
			toast.info('Short-Code Validated', `Device: ${res.device_name} (${res.device_fingerprint})`);
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Code Verification Failed: ' + msg);
		} finally {
			this.isVerifying = false;
		}
	}

	/**
	 * Approves the currently verified short-code challenge.
	 */
	async approveVerifiedChallenge(role?: DeviceRole): Promise<void> {
		if (!this.verifiedChallenge) return;
		this.isApproving = true;
		try {
			await pairingApi.approveChallenge(this.verifiedChallenge.challenge_id, {
				assigned_role: role ?? this.verifiedChallenge.requested_role
			});
			toast.success(
				'Device Approved',
				`Enrolled ${this.verifiedChallenge.device_name} successfully`
			);
			this.verifiedChallenge = null;
			this.shortCodeInput = '';
			await this.listDevices();
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Approval Error: ' + msg);
		} finally {
			this.isApproving = false;
		}
	}

	/**
	 * Lists all enrolled devices.
	 */
	async listDevices(): Promise<void> {
		try {
			const res = await pairingApi.listEnrolledDevices();
			this.enrolledDevices = res.devices || [];
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to list devices: ' + msg);
		}
	}

	/**
	 * Instantly revokes an enrolled device and terminates its sessions.
	 */
	async revoke(deviceId: string): Promise<void> {
		this.isRevoking = deviceId;
		try {
			await pairingApi.revokeDevice(deviceId);
			toast.success('Device Revoked', `Revoked device ${deviceId.slice(0, 8)}`);
			await this.listDevices();
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Revocation Error: ' + msg);
		} finally {
			this.isRevoking = null;
		}
	}

	openModal(tab: 'qr' | 'code' | 'devices' = 'qr'): void {
		this.activeTab = tab;
		this.isPairingModalOpen = true;
		if (tab === 'devices') {
			void this.listDevices();
		} else if (tab === 'qr') {
			void this.generateQuickConnect();
		}
	}

	closeModal(): void {
		this.stopChallengeTimers();
		this.isPairingModalOpen = false;
	}
}

export const pairingStore = new PairingStore();
