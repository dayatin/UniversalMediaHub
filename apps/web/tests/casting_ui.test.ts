import { describe, it, expect, vi, beforeEach } from 'vitest';
import { CAST_PROTOCOL_META, type CastSessionState } from '../src/lib/types/casting';

const mockTargets = [
	{
		id: 'android_tv-abc123def456',
		name: 'Living Room Google TV',
		model: 'Google TV Streamer 4K',
		manufacturer: 'Google',
		protocol: 'android_tv' as const,
		host: '192.168.1.90',
		port: 6466,
		location_url: null,
		control_url: null,
		discovery_source: 'manual',
		capabilities: ['video', 'audio'],
		is_online: true,
		last_seen_epoch_secs: 1700000100
	}
];

let activeMockSession: CastSessionState = {
	cast_session_id: 'cast_atv_001',
	target_id: 'android_tv-abc123def456',
	target_name: 'Living Room Google TV',
	protocol: 'android_tv',
	account_id: 'acc_admin',
	media_id: 'ben10_ep1',
	version_id: 'v_1080p',
	title: 'Ben 10 — Episode 1',
	subtitle: 'Season 4 • Episode 1',
	stream_url: 'http://127.0.0.1:8080/api/v1/streaming/direct/ben10_ep1/v_1080p?token=tok',
	playback_state: 'Playing',
	position_secs: 95,
	duration_secs: 1350,
	volume: 1.0,
	is_muted: false,
	transport_status: 'umh_ws_ready',
	updated_epoch_secs: 1700000300
};

vi.mock('../src/lib/api/casting', () => ({
	castingApi: {
		listTargets: vi.fn(async () => [...mockTargets]),
		discoverLan: vi.fn(async () => ({
			targets: [...mockTargets],
			scanned_protocols: ['ssdp_mediarenderer', 'mdns_chromecast', 'mdns_android_tv'],
			scan_duration_ms: 185
		})),
		registerManualTarget: vi.fn(async (req) => ({
			id: `manual-${req.host}`,
			name: req.name,
			model: req.model ?? null,
			manufacturer: null,
			protocol: req.protocol,
			host: req.host,
			port: req.port ?? CAST_PROTOCOL_META[req.protocol as keyof typeof CAST_PROTOCOL_META].defaultPort,
			location_url: null,
			control_url: null,
			discovery_source: 'manual',
			capabilities: ['video', 'audio'],
			is_online: true,
			last_seen_epoch_secs: 1700000200
		})),
		removeTarget: vi.fn(async (id: string) => ({ removed: true, id })),
		listCastSessions: vi.fn(async () => [activeMockSession]),
		handoverPlayback: vi.fn(async (req) => ({
			...activeMockSession,
			target_id: req.target_id,
			media_id: req.media_id,
			position_secs: req.position_secs ?? 0
		})),
		controlCastSession: vi.fn(async (_sid, req) => {
			if (req.command === 'toggle_play_pause') {
				activeMockSession = {
					...activeMockSession,
					playback_state: activeMockSession.playback_state === 'Playing' ? 'Paused' : 'Playing'
				};
			} else if (req.command === 'seek' && req.position_secs !== undefined) {
				activeMockSession = { ...activeMockSession, position_secs: req.position_secs };
			} else if (req.command === 'set_volume' && req.volume !== undefined) {
				activeMockSession = { ...activeMockSession, volume: req.volume };
			}
			return activeMockSession;
		}),
		stopCastSession: vi.fn(async () => ({
			...activeMockSession,
			playback_state: 'Stopped'
		}))
	}
}));

import { CastStore } from '../src/lib/stores/casting.svelte';
import { wsClient } from '../src/lib/api/ws';

describe('Cast Discovery, Handover & Remote Control Contracts', () => {
	let store: CastStore;

	beforeEach(() => {
		store = new CastStore();
	});

	it('scans LAN targets and preserves protocol metadata', async () => {
		expect(store.targets).toHaveLength(0);
		await store.scanLan(200);

		expect(store.isScanning).toBe(false);
		expect(store.targets).toHaveLength(1);
		expect(store.targets[0].name).toBe('Living Room Google TV');
		expect(store.lastScanDurationMs).toBe(185);
		expect(store.scannedProtocols).toContain('mdns_chromecast');
	});

	it('registers manual target, selects it, and removes it cleanly', async () => {
		const added = await store.registerManualTarget({
			name: 'Bedroom LG OLED',
			host: '192.168.1.95',
			protocol: 'dlna',
			model: 'LG WebOS TV'
		});

		expect(added).not.toBeNull();
		expect(added?.port).toBe(1900);
		expect(store.selectedTargetId).toBe(added?.id);
		expect(store.selectedTarget?.name).toBe('Bedroom LG OLED');

		await store.removeTarget(added!.id);
		expect(store.selectedTargetId).toBeNull();
		expect(store.targets).toHaveLength(0);
	});

	it('hands over playback, dispatches remote controls, and syncs cross-device WebSocket events', async () => {
		const handed = await store.handoverPlayback({
			target_id: 'android_tv-abc123def456',
			media_id: 'ben10_ep1',
			version_id: 'v_1080p',
			title: 'Ben 10 — Episode 1',
			position_secs: 95,
			duration_secs: 1350
		});

		expect(handed).not.toBeNull();
		expect(store.isCastingMedia('ben10_ep1')).toBe(true);

		await store.togglePlayPause();
		expect(store.activeCastSession?.playback_state).toBe('Paused');

		await store.seekTo(300);
		expect(store.activeCastSession?.position_secs).toBe(300);

		await store.setVolume(0.5);
		expect(store.activeCastSession?.volume).toBe(0.5);

		// Simulate cross-device WebSocket CastSessionState push (Rust ServerMessage::Event shape)
		(wsClient as any).handleMessage(
			JSON.stringify({
				type: 'Event',
				data: {
					topic: 'cast:android_tv-abc123def456',
					timestamp_ms: 1700000500000,
					type: 'CastSessionState',
					payload: {
						...activeMockSession,
						position_secs: 512,
						playback_state: 'Playing'
					}
				}
			})
		);
		expect(store.activeCastSession?.position_secs).toBe(512);
		expect(store.activeCastSession?.playback_state).toBe('Playing');

		await store.stopSession();
		expect(store.activeCastSession).toBeNull();
		expect(store.isCastingMedia('ben10_ep1')).toBe(false);
	});
});
