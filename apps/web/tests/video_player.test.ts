import { describe, it, expect, vi, beforeEach } from 'vitest';
import { playerStore } from '../src/lib/stores/player.svelte';
import { streamingApi } from '../src/lib/api/streaming';
import { mediaApi } from '../src/lib/api/media';
import { api } from '../src/lib/api/client';
import type { StreamingSession, EvaluateDecisionResponse } from '../src/lib/types/streaming';

const mockSession: StreamingSession = {
	id: 'sess-1234',
	media_id: 'mov-1',
	version_id: 'v-1080p',
	category: 'Remux',
	effective_bitrate_kbps: 8000,
	duration_secs: 7200,
	current_position_secs: 0,
	started_at: '2026-11-29T12:00:00Z',
	last_heartbeat_at: '2026-11-29T12:00:00Z',
	master_playlist_url: '/api/v1/streaming/hls/sess-1234/master.m3u8'
};

describe('Player Store & Playback Controller (Subphase 2.2.7)', () => {
	beforeEach(() => {
		playerStore.activeSession = null;
		playerStore.mediaId = null;
		playerStore.versionId = null;
		playerStore.title = '';
		playerStore.status = 'idle';
		playerStore.currentTime = 0;
		playerStore.duration = 0;
		playerStore.selectedQualityIndex = -1;
		playerStore.selectedAudioTrackId = 0;
		playerStore.selectedSubtitleTrackId = -1;
	});

	it('initializes in idle state with default parameters', () => {
		expect(playerStore.status).toBe('idle');
		expect(playerStore.activeSession).toBeNull();
		expect(playerStore.progressRatio).toBe(0);
		expect(playerStore.volume).toBe(1.0);
		expect(playerStore.isMuted).toBe(false);
		expect(playerStore.playbackRate).toBe(1.0);
	});

	it('detects client device profile capabilities', () => {
		const profile = playerStore.detectClientProfile();
		expect(profile).toHaveProperty('supports_h264');
		expect(profile).toHaveProperty('supports_hevc');
		expect(profile).toHaveProperty('max_resolution');
		expect(profile.audio_codecs).toContain('Aac');
	});

	it('calculates progressRatio accurately from currentTime and duration', () => {
		playerStore.duration = 1000;
		playerStore.currentTime = 250;
		expect(playerStore.progressRatio).toBe(0.25);

		playerStore.currentTime = 750;
		expect(playerStore.progressRatio).toBe(0.75);

		playerStore.currentTime = 1200; // clamp above 1
		expect(playerStore.progressRatio).toBe(1.0);
	});

	it('updates quality, audio, and subtitle track selections', () => {
		playerStore.setQuality(2);
		expect(playerStore.selectedQualityIndex).toBe(2);

		playerStore.setAudioTrack(1);
		expect(playerStore.selectedAudioTrackId).toBe(1);

		playerStore.setSubtitleTrack(0);
		expect(playerStore.selectedSubtitleTrackId).toBe(0);

		playerStore.setSubtitleTrack(-1); // Turn off
		expect(playerStore.selectedSubtitleTrackId).toBe(-1);
	});

	it('loads session and sends heartbeats', async () => {
		const startSpy = vi.spyOn(streamingApi, 'startSession').mockResolvedValue(mockSession);
		const watchSpy = vi.spyOn(mediaApi, 'getWatchProgress').mockResolvedValue({
			media_id: 'mov-1',
			profile_id: 'prof-1',
			position_secs: 150,
			duration_secs: 7200,
			state: 'InProgress',
			progress_ratio: 0.02,
			play_count: 0,
			last_played_at: '2026-11-29T12:00:00Z',
			subtitle_enabled: false
		});
		const heartbeatSpy = vi.spyOn(streamingApi, 'sendHeartbeat').mockResolvedValue({
			session_id: 'sess-1234',
			recorded_position_secs: 150,
			session_active: true,
			message: 'Heartbeat acknowledged'
		});
		const updateWatchSpy = vi.spyOn(mediaApi, 'updateWatchProgress').mockResolvedValue({
			media_id: 'mov-1',
			profile_id: 'prof-1',
			position_secs: 150,
			duration_secs: 7200,
			state: 'InProgress',
			progress_ratio: 0.02,
			play_count: 0,
			last_played_at: '2026-11-29T12:00:00Z',
			subtitle_enabled: false
		});

		await playerStore.loadAndPlay('mov-1', 'v-1080p', 'Interstellar');
		expect(startSpy).toHaveBeenCalled();
		expect(playerStore.status).toBe('playing');
		expect(playerStore.duration).toBe(7200);

		// Send manual heartbeat
		await playerStore.sendHeartbeat();
		expect(heartbeatSpy).toHaveBeenCalledWith('sess-1234', 150, false);
		expect(updateWatchSpy).toHaveBeenCalled();

		startSpy.mockRestore();
		watchSpy.mockRestore();
		heartbeatSpy.mockRestore();
		updateWatchSpy.mockRestore();
	});

	it('terminates active session cleanly upon stopAndClose', async () => {
		playerStore.activeSession = mockSession;
		playerStore.mediaId = 'mov-1';
		playerStore.duration = 7200;
		playerStore.currentTime = 3600;

		const terminateSpy = vi.spyOn(streamingApi, 'terminateSession').mockResolvedValue();
		const updateWatchSpy = vi.spyOn(mediaApi, 'updateWatchProgress').mockResolvedValue({} as any);

		await playerStore.stopAndClose();
		expect(terminateSpy).toHaveBeenCalledWith('sess-1234');
		expect(updateWatchSpy).toHaveBeenCalledWith({
			media_id: 'mov-1',
			position_secs: 3600,
			duration_secs: 7200
		});
		expect(playerStore.activeSession).toBeNull();
		expect(playerStore.status).toBe('idle');

		terminateSpy.mockRestore();
		updateWatchSpy.mockRestore();
	});
});

describe('Streaming REST API Client (Subphase 2.2.7)', () => {
	it('calls POST /api/v1/streaming/decision', async () => {
		const spy = vi.spyOn(api, 'post').mockResolvedValue({
			category: 'DirectPlay',
			consumes_transcode_slot: false,
			is_direct_play: true,
			is_remux: false,
			is_audio_transcode: false,
			is_full_transcode: false,
			effective_bitrate_kbps: 15000,
			decision: {}
		} as EvaluateDecisionResponse);

		const res = await streamingApi.evaluateDecision({
			client_profile: playerStore.detectClientProfile(),
			media_version: {
				version_id: 'v1',
				file_id: 'f1',
				host_id: 'h1',
				resolution: '1080p',
				width: 1920,
				height: 1080,
				video_codec: 'h264',
				bitrate_kbps: 15000,
				hdr: 'Sdr',
				frame_rate: 24,
				audio_streams: [],
				subtitle_streams: []
			}
		});

		expect(spy).toHaveBeenCalledWith('/api/v1/streaming/decision', expect.any(Object));
		expect(res.category).toBe('DirectPlay');
		spy.mockRestore();
	});

	it('constructs correct HLS, direct stream, and subtitle URLs with auth tokens', () => {
		vi.spyOn(api, 'getBaseUrl').mockReturnValue('http://localhost:8080');
		vi.spyOn(api, 'getAccessToken').mockReturnValue('jwt-token-xyz');

		const hlsUrl = streamingApi.getMasterPlaylistUrl('sess-100');
		expect(hlsUrl).toBe('http://localhost:8080/api/v1/streaming/hls/sess-100/master.m3u8?token=jwt-token-xyz');

		const directUrl = streamingApi.getDirectStreamUrl('mov-1', 'v-1');
		expect(directUrl).toBe('http://localhost:8080/api/v1/streaming/direct/mov-1/v-1?token=jwt-token-xyz');

		const subUrl = streamingApi.getSubtitleUrl('mov-1', 0);
		expect(subUrl).toBe('http://localhost:8080/api/v1/streaming/subtitles/mov-1/0?token=jwt-token-xyz');

		vi.restoreAllMocks();
	});
});
