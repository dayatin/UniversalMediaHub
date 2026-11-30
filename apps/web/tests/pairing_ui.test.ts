import { describe, it, expect, vi, beforeEach } from 'vitest';
import { pairingStore } from '../src/lib/stores/pairing.svelte';
import { pairingApi } from '../src/lib/api/pairing';
import { api } from '../src/lib/api/client';
import type {
	PairingChallengeResponse,
	ChallengeStatusResponse,
	VerifyCodeResponse,
	EnrolledDevice
} from '../src/lib/types/pairing';

const mockChallenge: PairingChallengeResponse = {
	challenge_id: 'chal-1234567890abcdef',
	short_code: 'ABCD-EFGH',
	qr_payload: 'umh://pair?cid=chal-1234567890abcdef&hub=UMH-DEV-1111',
	device_fingerprint: 'UMH-DEV-ABCD-1234-5678',
	hub_fingerprint: 'UMH-DEV-1111-2222-3333',
	created_at_epoch_secs: 1700000000,
	expires_at_epoch_secs: 1700000300,
	remaining_secs: 300
};

const mockDevices: EnrolledDevice[] = [
	{
		device_id: 'dev-tv-1',
		device_name: 'Living Room Android TV',
		role: 'MediaConsumer',
		visual_fingerprint: 'UMH-DEV-9999-8888-7777',
		signing_public_hex: 'a'.repeat(64),
		agreement_public_hex: 'b'.repeat(64),
		enrolled_by_account_id: 'acc-admin',
		granted_root_ids: ['root-1', 'root-2'],
		enrolled_at_epoch_secs: 1700000000,
		last_seen_epoch_secs: 1700001000,
		is_revoked: false
	}
];

describe('Pairing Store (Subphase 2.2.9)', () => {
	beforeEach(() => {
		pairingStore.activeChallenge = null;
		pairingStore.countdownSecs = 300;
		pairingStore.challengeState = 'idle';
		pairingStore.enrolledDevices = [];
		pairingStore.isPairingModalOpen = false;
		pairingStore.verifiedChallenge = null;
		pairingStore.stopChallengeTimers();
	});

	it('initializes pairingStore with default state', () => {
		expect(pairingStore.activeChallenge).toBeNull();
		expect(pairingStore.challengeState).toBe('idle');
		expect(pairingStore.countdownSecs).toBe(300);
		expect(pairingStore.enrolledDevices.length).toBe(0);
		expect(pairingStore.isPairingModalOpen).toBe(false);
	});

	it('starts new pairing challenge and initializes countdown', async () => {
		const spy = vi.spyOn(pairingApi, 'initiatePairingChallenge').mockResolvedValue(mockChallenge);

		await pairingStore.startNewChallenge('Maya iPad', 'MediaConsumer');

		expect(spy).toHaveBeenCalled();
		expect(pairingStore.activeChallenge).toEqual(mockChallenge);
		expect(pairingStore.challengeState).toBe('PendingApproval');
		expect(pairingStore.countdownSecs).toBe(300);

		pairingStore.stopChallengeTimers();
		spy.mockRestore();
	});

	it('opens modal with target tab and closes cleanly', () => {
		pairingStore.openModal('devices');
		expect(pairingStore.isPairingModalOpen).toBe(true);
		expect(pairingStore.activeTab).toBe('devices');

		pairingStore.closeModal();
		expect(pairingStore.isPairingModalOpen).toBe(false);
	});

	it('verifies short code and updates verifiedChallenge state', async () => {
		const verifySpy = vi.spyOn(pairingApi, 'verifyShortCode').mockResolvedValue({
			challenge_id: 'chal-1234567890abcdef',
			device_name: 'Living Room TV',
			device_fingerprint: 'UMH-DEV-1234-5678-9012',
			requested_role: 'MediaConsumer',
			is_valid: true
		} as VerifyCodeResponse);

		await pairingStore.verifyCode('ABCD-EFGH');

		expect(verifySpy).toHaveBeenCalledWith('ABCD-EFGH');
		expect(pairingStore.verifiedChallenge?.device_name).toBe('Living Room TV');

		verifySpy.mockRestore();
	});

	it('approves verified challenge and clears candidate state', async () => {
		pairingStore.verifiedChallenge = {
			challenge_id: 'chal-1234567890abcdef',
			device_name: 'Living Room TV',
			device_fingerprint: 'UMH-DEV-1234-5678-9012',
			requested_role: 'MediaConsumer',
			is_valid: true
		};

		const approveSpy = vi.spyOn(pairingApi, 'approveChallenge').mockResolvedValue({});
		const listSpy = vi.spyOn(pairingApi, 'listEnrolledDevices').mockResolvedValue({
			devices: mockDevices,
			total_count: 1
		});

		await pairingStore.approveVerifiedChallenge('MediaConsumer');

		expect(approveSpy).toHaveBeenCalledWith('chal-1234567890abcdef', {
			assigned_role: 'MediaConsumer'
		});
		expect(pairingStore.verifiedChallenge).toBeNull();
		expect(pairingStore.enrolledDevices.length).toBe(1);

		approveSpy.mockRestore();
		listSpy.mockRestore();
	});

	it('revokes enrolled device and refreshes device list', async () => {
		const revokeSpy = vi.spyOn(pairingApi, 'revokeDevice').mockResolvedValue({
			status: 'revoked',
			device_id: 'dev-tv-1'
		});
		const listSpy = vi.spyOn(pairingApi, 'listEnrolledDevices').mockResolvedValue({
			devices: [],
			total_count: 0
		});

		await pairingStore.revoke('dev-tv-1');

		expect(revokeSpy).toHaveBeenCalledWith('dev-tv-1');
		expect(listSpy).toHaveBeenCalled();
		expect(pairingStore.enrolledDevices.length).toBe(0);

		revokeSpy.mockRestore();
		listSpy.mockRestore();
	});
});

describe('Pairing REST API Client (Subphase 2.2.9)', () => {
	it('calls POST /api/v1/pairing/challenges with ECDH keypairs and role', async () => {
		const spy = vi.spyOn(api, 'post').mockResolvedValue(mockChallenge);

		const res = await pairingApi.initiatePairingChallenge({
			device_signing_public: '11'.repeat(32),
			device_agreement_public: '22'.repeat(32),
			device_name: 'Test Device',
			requested_role: 'MediaConsumer'
		});

		expect(spy).toHaveBeenCalledWith('/api/v1/pairing/challenges', expect.any(Object));
		expect(res.short_code).toBe('ABCD-EFGH');
		spy.mockRestore();
	});

	it('calls GET /api/v1/pairing/challenges/:id/status', async () => {
		const spy = vi.spyOn(api, 'get').mockResolvedValue({
			challenge_id: 'chal-1',
			state: 'Approved',
			is_approved: true,
			remaining_secs: 250
		} as ChallengeStatusResponse);

		const res = await pairingApi.pollChallengeStatus('chal-1');
		expect(spy).toHaveBeenCalledWith('/api/v1/pairing/challenges/chal-1/status');
		expect(res.is_approved).toBe(true);
		spy.mockRestore();
	});

	it('calls POST /api/v1/pairing/verify-code with capitalized formatted code', async () => {
		const spy = vi.spyOn(api, 'post').mockResolvedValue({
			challenge_id: 'chal-1',
			device_name: 'Phone',
			device_fingerprint: 'UMH-DEV-1',
			requested_role: 'MediaConsumer',
			is_valid: true
		} as VerifyCodeResponse);

		const res = await pairingApi.verifyShortCode('abcd-efgh');
		expect(spy).toHaveBeenCalledWith('/api/v1/pairing/verify-code', {
			short_code: 'ABCD-EFGH'
		});
		expect(res.is_valid).toBe(true);
		spy.mockRestore();
	});

	it('calls GET /api/v1/devices and DELETE /api/v1/devices/:id', async () => {
		const getSpy = vi.spyOn(api, 'get').mockResolvedValue({
			devices: mockDevices,
			total_count: 1
		});
		const delSpy = vi.spyOn(api, 'delete').mockResolvedValue({
			status: 'revoked',
			device_id: 'dev-tv-1'
		});

		const list = await pairingApi.listEnrolledDevices();
		expect(getSpy).toHaveBeenCalledWith('/api/v1/devices');
		expect(list.devices.length).toBe(1);

		const revokeRes = await pairingApi.revokeDevice('dev-tv-1');
		expect(delSpy).toHaveBeenCalledWith('/api/v1/devices/dev-tv-1');
		expect(revokeRes.status).toBe('revoked');

		getSpy.mockRestore();
		delSpy.mockRestore();
	});
});
