import { describe, it, expect, vi, beforeEach } from 'vitest';
import { playerStore } from '../src/lib/stores/player.svelte';
import { audioStore, resolveTrackSourceTarget } from '../src/lib/stores/audio.svelte';
import {
	probeBrowserMediaCapabilities,
	resetBrowserMediaProbeCacheForTest
} from '../src/lib/components/player/webCodecsProbe';
import pageRaw from '../src/routes/+page.svelte?raw';
import audioMiniRaw from '../src/lib/components/player/AudioMiniPlayer.svelte?raw';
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

	it('scales initial ABR network bitrate estimate based on connection quality and saveData', () => {
		const origNav = globalThis.navigator;
		vi.stubGlobal('navigator', {
			connection: { effectiveType: '2g', saveData: false, downlink: 0.3, rtt: 400 }
		});
		expect(playerStore.estimateInitialNetworkBps()).toBe(350_000);

		vi.stubGlobal('navigator', {
			connection: { effectiveType: '3g', saveData: false, downlink: 1.5, rtt: 150 }
		});
		expect(playerStore.estimateInitialNetworkBps()).toBe(900_000);

		vi.stubGlobal('navigator', {
			connection: { effectiveType: '4g', saveData: false, downlink: 10, rtt: 30 }
		});
		expect(playerStore.estimateInitialNetworkBps()).toBe(7_000_000);

		vi.stubGlobal('navigator', origNav);
	});

	it('cycles GPU detail enhancer modes and auto-activates for 480p/360p/240p streams', () => {
		playerStore.upscaleMode = 'auto';
		playerStore.activeQualityLabel = '1080p';
		expect(playerStore.isUpscaleActive).toBe(false);

		playerStore.activeQualityLabel = '360p (0.6 Mbps)';
		expect(playerStore.isUpscaleActive).toBe(true);

		playerStore.activeQualityLabel = '240p (0.3 Mbps)';
		expect(playerStore.isUpscaleActive).toBe(true);

		playerStore.cycleUpscaleMode(); // -> on
		playerStore.activeQualityLabel = '1080p';
		expect(playerStore.upscaleMode).toBe('on');
		expect(playerStore.isUpscaleActive).toBe(true);

		playerStore.cycleUpscaleMode(); // -> off
		playerStore.activeQualityLabel = '240p';
		expect(playerStore.upscaleMode).toBe('off');
		expect(playerStore.isUpscaleActive).toBe(false);

		playerStore.cycleUpscaleMode(); // -> auto
		expect(playerStore.upscaleMode).toBe('auto');
	});

	it('populates embedded audio & subtitle tracks from session and switches audio track preserving position', async () => {
		const trackSession: StreamingSession = {
			...mockSession,
			id: 'sess-tracks-1',
			audio_streams: [
				{ stream_index: 1, codec: 'Aac', channels: 'Stereo', language: 'eng', title: 'English Stereo', is_default: true },
				{ stream_index: 2, codec: 'Ac3', channels: 'Surround51', language: 'jpn', title: 'Japanese Original', is_default: false }
			],
			subtitle_streams: [
				{ stream_index: 3, codec: 'SubRip', language: 'eng', title: 'English SDH', is_default: true, is_forced: false, is_sdh: true, is_external: false }
			],
			selected_audio_index: 1,
			selected_subtitle_index: null
		};
		const switchedSession: StreamingSession = {
			...trackSession,
			id: 'sess-tracks-2',
			selected_audio_index: 2
		};

		vi.spyOn(mediaApi, 'getWatchProgress').mockRejectedValue(new Error('not found'));
		const startSpy = vi
			.spyOn(streamingApi, 'startSession')
			.mockResolvedValueOnce(trackSession)
			.mockResolvedValueOnce(switchedSession);

		await playerStore.loadAndPlay('mov-1', 'v-1080p', 'Track Test', '');
		expect(playerStore.audioTracks.length).toBe(2);
		expect(playerStore.audioTracks[1].label).toContain('JPN');
		expect(playerStore.subtitleTracks.length).toBe(1);
		expect(playerStore.subtitleTracks[0].label).toContain('SDH');
		expect(playerStore.selectedAudioTrackId).toBe(1);

		playerStore.currentTime = 42;
		await playerStore.switchAudioTrack(2);

		expect(startSpy).toHaveBeenLastCalledWith(
			expect.objectContaining({
				replace_session_id: 'sess-tracks-1',
				options: expect.objectContaining({ selected_audio_index: 2 })
			})
		);
		expect(playerStore.selectedAudioTrackId).toBe(2);
		expect(playerStore.currentTime).toBe(42);
	});

	it('performs server-assisted fast seek via start_secs and updates streamOffsetSecs', async () => {
		const initialSession: StreamingSession = { ...mockSession, id: 'sess-seek-1', start_offset_secs: 0 };
		const seekedSession: StreamingSession = { ...mockSession, id: 'sess-seek-2', start_offset_secs: 615 };

		vi.spyOn(mediaApi, 'getWatchProgress').mockRejectedValue(new Error('not found'));
		const startSpy = vi
			.spyOn(streamingApi, 'startSession')
			.mockResolvedValueOnce(initialSession)
			.mockResolvedValueOnce(seekedSession);

		await playerStore.loadAndPlay('mov-1', 'v-1080p', 'Seek Test', '');
		expect(playerStore.streamOffsetSecs).toBe(0);

		await playerStore.seekTranscodeTo(615);
		expect(startSpy).toHaveBeenLastCalledWith(
			expect.objectContaining({
				replace_session_id: 'sess-seek-1',
				start_secs: 615
			})
		);
		expect(playerStore.activeSession?.id).toBe('sess-seek-2');
		expect(playerStore.streamOffsetSecs).toBe(615);
		expect(playerStore.currentTime).toBe(615);
	});

	it('persists and restores Cinema, Minimal, and Theater player skins', () => {
		const storageMap = new Map<string, string>();
		const origWin = globalThis.window;
		vi.stubGlobal('window', {
			localStorage: {
				getItem: (k: string) => storageMap.get(k) ?? null,
				setItem: (k: string, v: string) => {
					storageMap.set(k, v);
				}
			}
		});

		playerStore.setSkin('theater');
		expect(playerStore.skin).toBe('theater');
		expect(storageMap.get('umh_player_skin')).toBe('theater');

		playerStore.cycleSkin();
		expect(playerStore.skin).toBe('cinema');

		playerStore.cycleSkin();
		expect(playerStore.skin).toBe('minimal');

		storageMap.set('umh_player_skin', 'theater');
		playerStore.initSkinPreferences();
		expect(playerStore.skin).toBe('theater');

		vi.stubGlobal('window', origWin);
	});

	it('builds trickplay frame & VTT cue URLs and persists subtitle style + playback rate preferences', async () => {
		const storageMap = new Map<string, string>();
		const origWin = globalThis.window;
		vi.stubGlobal('window', {
			localStorage: {
				getItem: (k: string) => storageMap.get(k) ?? null,
				setItem: (k: string, v: string) => {
					storageMap.set(k, v);
				},
				removeItem: (k: string) => {
					storageMap.delete(k);
				}
			}
		});

		const frameUrl = streamingApi.getTrickplayUrl('mov-1', 12.7, 5);
		expect(frameUrl).toContain('/api/v1/streaming/trickplay/mov-1?');
		expect(frameUrl).toContain('t=10');
		expect(frameUrl).toContain('interval=5');

		const cuesUrl = streamingApi.getTrickplayCuesUrl('mov-1', 10);
		expect(cuesUrl).toContain('/api/v1/streaming/trickplay/mov-1/cues.vtt?');
		expect(cuesUrl).toContain('interval=10');

		playerStore.setPlaybackRate(1.5);
		playerStore.updateSubtitleStyle({
			fontSize: 'xlarge',
			textColor: '#fde047',
			bgOpacity: 0.85,
			edgeStyle: 'outline',
			offsetMs: -500
		});

		expect(storageMap.get('umh_player_rate')).toBe('1.5');
		const savedStyle = JSON.parse(storageMap.get('umh_subtitle_prefs') || '{}');
		expect(savedStyle.fontSize).toBe('xlarge');
		expect(savedStyle.offsetMs).toBe(-500);

		// Reset and restore via initPreferences()
		playerStore.playbackRate = 1.0;
		playerStore.resetSubtitleStyle();
		storageMap.set('umh_player_rate', '1.25');
		storageMap.set(
			'umh_subtitle_prefs',
			JSON.stringify({
				fontSize: 'large',
				textColor: '#67e8f9',
				bgOpacity: 0.55,
				edgeStyle: 'shadow',
				offsetMs: 250
			})
		);
		storageMap.set('umh_player_pref_audio', 'jpn');
		storageMap.set('umh_player_pref_sub', 'eng');

		playerStore.initPreferences();
		expect(playerStore.playbackRate).toBe(1.25);
		expect(playerStore.subtitleStyle.fontSize).toBe('large');
		expect(playerStore.subtitleStyle.textColor).toBe('#67e8f9');
		expect(playerStore.subtitleStyle.offsetMs).toBe(250);
		expect(playerStore.preferredAudioLanguage).toBe('jpn');
		expect(playerStore.preferredSubtitleLanguage).toBe('eng');

		// Preferred language auto-matching on next media load
		const prefSession: StreamingSession = {
			...mockSession,
			id: 'sess-pref-1',
			selected_audio_index: null,
			selected_subtitle_index: null,
			audio_streams: [
				{ stream_index: 1, codec: 'Aac', channels: 'Stereo', language: 'eng', title: 'English', is_default: false },
				{ stream_index: 2, codec: 'Aac', channels: 'Stereo', language: 'jpn', title: 'Japanese', is_default: false }
			],
			subtitle_streams: [
				{ stream_index: 3, codec: 'SubRip', language: 'spa', title: 'Spanish', is_default: false, is_forced: false, is_sdh: false, is_external: false },
				{ stream_index: 4, codec: 'SubRip', language: 'eng', title: 'English', is_default: false, is_forced: false, is_sdh: false, is_external: false }
			]
		};
		vi.spyOn(mediaApi, 'getWatchProgress').mockRejectedValue(new Error('not found'));
		const startPrefSpy = vi.spyOn(streamingApi, 'startSession').mockResolvedValueOnce(prefSession);

		await playerStore.loadAndPlay('mov-1', 'v-1080p', 'Pref Test', '');
		expect(startPrefSpy).toHaveBeenLastCalledWith(
			expect.objectContaining({
				options: expect.objectContaining({
					preferred_audio_language: 'jpn',
					preferred_subtitle_language: 'eng'
				})
			})
		);
		expect(playerStore.selectedAudioTrackId).toBe(2);
		expect(playerStore.selectedSubtitleTrackId).toBe(4);

		vi.stubGlobal('window', origWin);
	});

	it('adapts HLS buffer sizing to connection quality and persists opt-in server upscale flag', async () => {
		const storageMap = new Map<string, string>();
		const origWin = globalThis.window;
		const origNav = globalThis.navigator;
		vi.stubGlobal('window', {
			localStorage: {
				getItem: (k: string) => storageMap.get(k) ?? null,
				setItem: (k: string, v: string) => {
					storageMap.set(k, v);
				},
				removeItem: (k: string) => {
					storageMap.delete(k);
				}
			}
		});

		vi.stubGlobal('navigator', { connection: { saveData: true, effectiveType: '2g' } });
		expect(playerStore.getAdaptiveBufferConfig().maxBufferLength).toBe(14);

		vi.stubGlobal('navigator', { connection: { saveData: false, effectiveType: '4g', downlink: 12 } });
		expect(playerStore.getAdaptiveBufferConfig().maxBufferLength).toBe(42);

		vi.spyOn(api, 'get').mockResolvedValueOnce({
			preferred_engine: 'IntelQsv',
			h264_encoder: 'h264_qsv',
			hevc_encoder: 'hevc_qsv',
			has_gpu_acceleration: true,
			available_engines: ['IntelQsv', 'CpuFallback'],
			max_concurrent_transcodes: 4,
			active_transcodes: 0,
			prefer_cpu_override: false,
			upscaling: {
				client_shader_supported: true,
				server_ai_upscaling: 'opt_in_lanczos',
				recommended_mode: 'client_compositor_sharpen'
			},
			segment_cache: {
				max_bytes: 268435456,
				current_bytes: 4096,
				entry_count: 1,
				hits: 3,
				misses: 1,
				evictions: 0
			},
			gpu_fallback_count: 0
		});
		await playerStore.loadCapabilities();
		expect(playerStore.capabilities?.upscaling.server_ai_upscaling).toBe('opt_in_lanczos');

		await playerStore.toggleServerUpscale();
		expect(playerStore.serverUpscale).toBe(true);
		expect(storageMap.get('umh_player_server_upscale')).toBe('1');

		playerStore.serverUpscale = false;
		playerStore.initPreferences();
		expect(playerStore.serverUpscale).toBe(true);

		vi.stubGlobal('navigator', origNav);
		vi.stubGlobal('window', origWin);
	});
});

describe('Subphase 4.1.2 Persistent Audio Mini-Player & Queue Store', () => {
	beforeEach(() => {
		audioStore.stop();
		audioStore.repeatMode = 'off';
	});

	const tracks = [
		{
			id: 'trk-1',
			file_id: 'D:\\Music\\Album\\01 Intro.flac',
			title: 'Intro',
			artist: 'UMH Artist',
			album: 'First Album',
			track_number: 1,
			disc_number: 1,
			duration_secs: 180,
			bitrate_kbps: 1411,
			codec: 'flac',
			sample_rate_hz: 44100,
			channels: 2
		},
		{
			id: 'trk-2',
			file_id: 'D:\\Music\\Album\\02 Horizon.mp3',
			title: 'Horizon',
			artist: 'UMH Artist',
			album: 'First Album',
			track_number: 2,
			disc_number: 1,
			duration_secs: 240,
			bitrate_kbps: 320,
			codec: 'mp3',
			sample_rate_hz: 44100,
			channels: 2
		}
	] as any[];

	it('manages track queue, next/previous transitions, seek, mute, and repeat cycles cleanly', () => {
		audioStore.playTrack(tracks[0], tracks);
		expect(audioStore.isActive).toBe(true);
		expect(audioStore.currentTrack?.id).toBe('trk-1');
		expect(audioStore.hasNext).toBe(true);
		expect(audioStore.hasPrevious).toBe(false);

		expect(audioStore.playNext()).toBe(true);
		expect(audioStore.currentTrack?.id).toBe('trk-2');
		expect(audioStore.hasNext).toBe(false);
		expect(audioStore.hasPrevious).toBe(true);

		// Enable wrap-around repeat
		audioStore.cycleRepeatMode();
		expect(audioStore.repeatMode).toBe('all');
		expect(audioStore.playNext()).toBe(true);
		expect(audioStore.currentTrack?.id).toBe('trk-1');

		// Seek past 3s restarts current track on previous
		audioStore.seekTo(25);
		expect(audioStore.currentTime).toBe(25);
		expect(audioStore.playPrevious()).toBe(true);
		expect(audioStore.currentTime).toBe(0);
		expect(audioStore.currentTrack?.id).toBe('trk-1');

		audioStore.stop();
		expect(audioStore.isActive).toBe(false);
	});

	it('resolves local track paths to enrolled StorageRoot download URLs cleanly', () => {
		const target = resolveTrackSourceTarget(tracks[0], [
			{
				root_id: 'root_music_01',
				name: 'Music Vault',
				host_device_id: 'dev-1',
				canonical_host_path: 'D:\\Music',
				storage_class: 'LocalDisk',
				access_mode: 'ReadOnly',
				status: 'Active',
				quota_bytes: null,
				used_bytes: 0,
				available_bytes: 1000,
				total_bytes: 1000,
				usage_percentage: 0,
				versioning_enabled: false,
				created_at: 0,
				updated_at: 0
			}
		]);
		expect(target.url).toContain('/api/v1/files/download?');
		expect(target.url).toContain('root_id=root_music_01');
		expect(target.url).toContain('Album%2F01+Intro.flac');
	});

	it('mounts AudioMiniPlayer at root page level outside activeTab branches so it survives route switches', () => {
		const mountIdx = pageRaw.indexOf('<AudioMiniPlayer />');
		const shellCloseIdx = pageRaw.indexOf('</Shell>');
		expect(mountIdx).toBeGreaterThan(shellCloseIdx);
		expect(audioMiniRaw).toContain('data-testid="audio-mini-player"');
		expect(audioMiniRaw).toContain('<audio');
	});
});

describe('Subphase 4.2.1 Client WebCodecs & MediaCapabilities CMAF Probe', () => {
	beforeEach(() => {
		resetBrowserMediaProbeCacheForTest();
	});

	it('detects HEVC and AV1 via MediaCapabilities & WebCodecs VideoDecoder without Safari-only lockdown', async () => {
		const origNav = globalThis.navigator;
		const origVd = (globalThis as any).VideoDecoder;

		vi.stubGlobal('navigator', {
			mediaCapabilities: {
				decodingInfo: vi.fn(async ({ video }: any) => ({
					supported:
						typeof video?.contentType === 'string' &&
						(video.contentType.includes('hvc1') || video.contentType.includes('avc1'))
				}))
			}
		});
		vi.stubGlobal('VideoDecoder', {
			isConfigSupported: vi.fn(async ({ codec }: { codec: string }) => ({
				supported: codec.startsWith('av01') || codec.startsWith('vp09')
			}))
		});

		const probed = await probeBrowserMediaCapabilities(true);
		expect(probed.probedViaMediaCapabilities).toBe(true);
		expect(probed.probedViaWebCodecs).toBe(true);
		expect(probed.supportsH264).toBe(true);
		expect(probed.supportsHevc).toBe(true);
		expect(probed.supportsAv1).toBe(true);
		expect(probed.supportsVp9).toBe(true);

		const profile = playerStore.detectClientProfile();
		expect(profile.supports_hevc).toBe(true);
		expect(profile.supports_av1).toBe(true);
		expect(profile.supports_vp9).toBe(true);

		vi.stubGlobal('navigator', origNav);
		vi.stubGlobal('VideoDecoder', origVd);
		resetBrowserMediaProbeCacheForTest();
	});
});
