/**
 * Reactive Svelte 5 player store and playback controller (`FR-STM-001`..`008`, `FR-MED-007`).
 */

import { streamingApi } from '../api/streaming';
import { mediaApi } from '../api/media';
import { toast } from './toast.svelte';
import type {
	StreamingSession,
	StreamingCapabilities,
	ClientDeviceProfile,
	QualityLevel,
	TrackOption
} from '../types/streaming';

export type PlayerStatus = 'idle' | 'loading' | 'playing' | 'paused' | 'buffering' | 'ended' | 'error';
export type UpscaleMode = 'auto' | 'on' | 'off';
export type PlayerSkin = 'cinema' | 'minimal' | 'theater';
export type SubtitleFontSize = 'small' | 'medium' | 'large' | 'xlarge';
export type SubtitleEdgeStyle = 'shadow' | 'outline' | 'none';

export interface SubtitleStylePreferences {
	fontSize: SubtitleFontSize;
	textColor: string;
	bgOpacity: number;
	edgeStyle: SubtitleEdgeStyle;
	offsetMs: number;
}

export const DEFAULT_SUBTITLE_STYLE: SubtitleStylePreferences = {
	fontSize: 'medium',
	textColor: '#ffffff',
	bgOpacity: 0.72,
	edgeStyle: 'shadow',
	offsetMs: 0
};

export interface PlayerSkinOption {
	id: PlayerSkin;
	label: string;
	description: string;
}

export const PLAYER_SKIN_OPTIONS: PlayerSkinOption[] = [
	{ id: 'cinema', label: 'Cinema', description: 'Widescreen dark vignette chrome with live stream telemetry' },
	{ id: 'minimal', label: 'Minimal', description: 'Clean distraction-free overlay hiding technical badges' },
	{ id: 'theater', label: 'Theater', description: 'Letterboxed ambient border with floating dock bar' }
];

const STORAGE_KEY_PLAYER_SKIN = 'umh_player_skin';
const STORAGE_KEY_SUBTITLE_PREFS = 'umh_subtitle_prefs';
const STORAGE_KEY_PLAYER_RATE = 'umh_player_rate';
const STORAGE_KEY_PREF_AUDIO = 'umh_player_pref_audio';
const STORAGE_KEY_PREF_SUB = 'umh_player_pref_sub';
const STORAGE_KEY_SERVER_UPSCALE = 'umh_player_server_upscale';

function isLowResQualityLabel(label: string): boolean {
	return /(?:^|\s)(240p|360p|480p)(?:\s|$)/i.test(label);
}

export class PlayerStore {
	activeSession = $state<StreamingSession | null>(null);
	mediaId = $state<string | null>(null);
	versionId = $state<string | null>(null);
	title = $state<string>('');
	subtitle = $state<string>('');
	status = $state<PlayerStatus>('idle');
	errorMessage = $state<string>('');
	currentTime = $state<number>(0);
	duration = $state<number>(0);
	volume = $state<number>(1.0);
	isMuted = $state<boolean>(false);
	playbackRate = $state<number>(1.0);
	qualityLevels = $state<QualityLevel[]>([]);
	selectedQualityIndex = $state<number>(-1); // -1 = Auto
	audioTracks = $state<TrackOption[]>([]);
	selectedAudioTrackId = $state<number>(0);
	subtitleTracks = $state<TrackOption[]>([]);
	selectedSubtitleTrackId = $state<number>(-1); // -1 = Off
	isFullscreen = $state<boolean>(false);
	isControlsVisible = $state<boolean>(true);
	activeQualityLabel = $state<string>('Auto');
	networkEstimateKbps = $state<number>(0);
	bufferAheadSecs = $state<number>(0);
	abrDowngradeCount = $state<number>(0);
	upscaleMode = $state<UpscaleMode>('auto');
	skin = $state<PlayerSkin>('cinema');
	subtitleStyle = $state<SubtitleStylePreferences>({ ...DEFAULT_SUBTITLE_STYLE });
	preferredAudioLanguage = $state<string | null>(null);
	preferredSubtitleLanguage = $state<string | null>(null);
	isPipActive = $state<boolean>(false);
	streamOffsetSecs = $state<number>(0);
	serverUpscale = $state<boolean>(false);
	capabilities = $state<StreamingCapabilities | null>(null);
	prefetchedSegments = $state<number>(0);
	activeQueueId = $state<string | null>(null);
	activeQueueName = $state<string>('');
	activeQueueItems = $state<Array<{ mediaId: string; versionId?: string; title: string; subtitle: string; durationSecs: number }>>([]);
	autoAdvanceQueue = $state<boolean>(true);

	private heartbeatTimer: ReturnType<typeof setInterval> | null = null;
	private controlsTimer: ReturnType<typeof setTimeout> | null = null;

	isUpscaleActive = $derived.by(() => {
		if (this.upscaleMode === 'on') return true;
		if (this.upscaleMode === 'off') return false;
		return isLowResQualityLabel(this.activeQualityLabel);
	});

	// Progress ratio (0.0 to 1.0)
	progressRatio = $derived.by(() => {
		if (this.duration <= 0) return 0;
		return Math.min(Math.max(this.currentTime / this.duration, 0), 1);
	});

	/**
	 * Estimates initial network bitrate in bps from Network Information API & display DPI/viewport.
	 */
	estimateInitialNetworkBps(): number {
		if (typeof navigator === 'undefined') return 2_500_000;
		const conn = (navigator as unknown as {
			connection?: { downlink?: number; rtt?: number; effectiveType?: string; saveData?: boolean };
		}).connection;
		if (!conn) return 2_500_000;
		if (conn.saveData || conn.effectiveType === 'slow-2g' || conn.effectiveType === '2g') {
			return 350_000;
		}
		if (conn.effectiveType === '3g' || (conn.rtt && conn.rtt > 350)) {
			return 900_000;
		}
		if (conn.downlink && conn.downlink > 0) {
			return Math.max(350_000, Math.round(conn.downlink * 700_000));
		}
		return 2_500_000;
	}

	/**
	 * Computes adaptive HLS lookahead & backbuffer lengths from network connection telemetry.
	 */
	getAdaptiveBufferConfig(): {
		backBufferLength: number;
		maxBufferLength: number;
		maxMaxBufferLength: number;
	} {
		if (typeof navigator === 'undefined') {
			return { backBufferLength: 60, maxBufferLength: 30, maxMaxBufferLength: 68 };
		}
		const conn = (navigator as unknown as {
			connection?: { downlink?: number; rtt?: number; effectiveType?: string; saveData?: boolean };
		}).connection;
		if (!conn) {
			return { backBufferLength: 60, maxBufferLength: 30, maxMaxBufferLength: 68 };
		}
		if (conn.saveData || conn.effectiveType === 'slow-2g' || conn.effectiveType === '2g') {
			return { backBufferLength: 20, maxBufferLength: 14, maxMaxBufferLength: 30 };
		}
		if (conn.effectiveType === '3g' || (conn.rtt && conn.rtt > 300)) {
			return { backBufferLength: 45, maxBufferLength: 24, maxMaxBufferLength: 50 };
		}
		if ((conn.downlink && conn.downlink >= 8) || conn.effectiveType === '4g') {
			return { backBufferLength: 90, maxBufferLength: 42, maxMaxBufferLength: 96 };
		}
		return { backBufferLength: 60, maxBufferLength: 30, maxMaxBufferLength: 68 };
	}

	/**
	 * Fetches host streaming, cache, and upscaling capabilities asynchronously.
	 */
	async loadCapabilities(): Promise<void> {
		try {
			this.capabilities = await streamingApi.getCapabilities();
		} catch {
			// Non-fatal; telemetry panel gracefully shows default capabilities
		}
	}

	/**
	 * Detects browser client capabilities into a ClientDeviceProfile.
	 */
	detectClientProfile(): ClientDeviceProfile {
		let supportsHevc = false;
		let supportsAv1 = false;
		let supportsVp9 = false;
		let supportsH264 = true;

		if (typeof window !== 'undefined' && typeof document !== 'undefined') {
			const v = document.createElement('video');
			supportsH264 = !!v.canPlayType('video/mp4; codecs="avc1.640028"');
			// Chromium/Edge MSE via hls.js cannot reliably play 10-bit/8-bit HEVC inside MPEG-TS
			// segments; restrict advertised HEVC direct-stream support to native Apple HLS players.
			const isNativeAppleHls =
				!!v.canPlayType('application/vnd.apple.mpegurl') && !('MediaSource' in window);
			supportsHevc =
				isNativeAppleHls &&
				(!!v.canPlayType('video/mp4; codecs="hvc1.1.6.L93.B0"') ||
					!!v.canPlayType('video/mp4; codecs="hev1.1.6.L93.B0"'));
			supportsAv1 = !!v.canPlayType('video/mp4; codecs="av01.0.08M.08"');
			supportsVp9 = !!v.canPlayType('video/webm; codecs="vp09.00.10.08"');
		}

		return {
			supports_hevc: supportsHevc,
			supports_av1: supportsAv1,
			supports_vp9: supportsVp9,
			supports_h264: supportsH264,
			max_resolution: 'Uhd4k',
			audio_codecs: ['Aac', 'Opus', 'Mp3', 'Flac'],
			display_width: typeof window !== 'undefined' ? window.innerWidth : 1920,
			display_height: typeof window !== 'undefined' ? window.innerHeight : 1080,
			is_hdr_capable: typeof window !== 'undefined' && window.matchMedia
				? window.matchMedia('(dynamic-range: high)').matches
				: false
		};
	}

	/**
	 * Initializes and establishes a new playback session (`FR-STM-001`, `FR-STM-002`).
	 */
	async loadAndPlay(
		mediaId: string,
		versionId?: string,
		title = '',
		subtitle = ''
	): Promise<void> {
		const previousSessionId = this.activeSession?.id;
		this.stopHeartbeats();
		this.status = 'loading';
		this.mediaId = mediaId;
		this.versionId = versionId ?? 'default';
		this.title = title;
		this.subtitle = subtitle;
		this.errorMessage = '';
		this.currentTime = 0;
		this.streamOffsetSecs = 0;
		this.activeQualityLabel = 'Auto';
		this.networkEstimateKbps = 0;
		this.bufferAheadSecs = 0;
		this.abrDowngradeCount = 0;
		this.audioTracks = [];
		this.subtitleTracks = [];
		this.selectedAudioTrackId = 0;
		this.selectedSubtitleTrackId = -1;

		let resumePosition = 0;
		let savedAudioStream: number | undefined;
		let savedSubtitleStream: number | undefined;

		try {
			// Check existing watch history progress for resume bookmarking & saved tracks
			try {
				const progress = await mediaApi.getWatchProgress(mediaId);
				if (progress && progress.position_secs > 0 && progress.state === 'InProgress') {
					resumePosition = progress.position_secs;
					this.currentTime = progress.position_secs;
				}
				if (progress?.selected_audio_stream != null) {
					savedAudioStream = progress.selected_audio_stream;
				}
				if (progress?.subtitle_enabled && progress?.selected_subtitle_stream != null) {
					savedSubtitleStream = progress.selected_subtitle_stream;
				}
			} catch {
				// No prior watch history; start from 0
			}

			const clientProfile = this.detectClientProfile();
			const hasOptions =
				savedAudioStream !== undefined ||
				savedSubtitleStream !== undefined ||
				this.preferredAudioLanguage !== null ||
				this.preferredSubtitleLanguage !== null ||
				this.serverUpscale;
			const session = await streamingApi.startSession({
				media_id: mediaId,
				version_id: this.versionId,
				client_profile: clientProfile,
				options: hasOptions
					? {
							selected_audio_index: savedAudioStream,
							selected_subtitle_index: savedSubtitleStream,
							preferred_audio_language: this.preferredAudioLanguage ?? undefined,
							preferred_subtitle_language: this.preferredSubtitleLanguage ?? undefined,
							server_upscale: this.serverUpscale || undefined
						}
					: undefined,
				replace_session_id: previousSessionId,
				start_secs: resumePosition >= 2 ? resumePosition : undefined
			});

			this.activeSession = session;
			this.duration = session.duration_secs || 0;
			this.streamOffsetSecs = session.start_offset_secs ?? 0;
			this.currentTime = this.streamOffsetSecs > 0 ? this.streamOffsetSecs : resumePosition;
			this.syncTracksFromSession(session, savedAudioStream, savedSubtitleStream);
			this.status = 'playing';

			// Start 10-second periodic heartbeat loop (FR-STM-003)
			this.startHeartbeats();
		} catch (err: unknown) {
			this.status = 'error';
			this.errorMessage = err instanceof Error ? err.message : String(err);
			toast.error('Playback Error: ' + this.errorMessage);
		}
	}

	private syncTracksFromSession(
		session: StreamingSession,
		savedAudioStream?: number,
		savedSubtitleStream?: number
	): void {
		const rawAudio = session.audio_streams ?? [];
		this.audioTracks = rawAudio.map((a, idx) => {
			const parts = [
				a.title?.trim(),
				a.language ? a.language.toUpperCase() : undefined,
				a.codec,
				a.channels
			].filter(Boolean);
			return {
				id: a.stream_index,
				label: parts.length > 0 ? parts.join(' • ') : `Track ${idx + 1}`,
				language: a.language,
				codec: a.codec,
				isDefault: a.is_default
			};
		});

		const rawSubs = session.subtitle_streams ?? [];
		this.subtitleTracks = rawSubs.map((s, idx) => {
			const flags = [s.is_forced ? 'Forced' : '', s.is_sdh ? 'SDH' : ''].filter(Boolean).join('/');
			const parts = [
				s.title?.trim(),
				s.language ? s.language.toUpperCase() : undefined,
				s.codec,
				flags || undefined
			].filter(Boolean);
			return {
				id: s.stream_index,
				label: parts.length > 0 ? parts.join(' • ') : `Subtitle ${idx + 1}`,
				language: s.language,
				codec: s.codec,
				isDefault: s.is_default
			};
		});

		const prefAudioByLang = this.preferredAudioLanguage
			? this.audioTracks.find(
					(t) => t.language && t.language.toLowerCase() === this.preferredAudioLanguage?.toLowerCase()
				)?.id
			: undefined;

		const preferredAudio =
			session.selected_audio_index ??
			savedAudioStream ??
			prefAudioByLang ??
			this.audioTracks.find((t) => t.isDefault)?.id ??
			this.audioTracks[0]?.id ??
			0;
		this.selectedAudioTrackId = preferredAudio;

		const prefSubByLang = this.preferredSubtitleLanguage
			? this.subtitleTracks.find(
					(t) => t.language && t.language.toLowerCase() === this.preferredSubtitleLanguage?.toLowerCase()
				)?.id
			: undefined;

		const preferredSub = session.selected_subtitle_index ?? savedSubtitleStream ?? prefSubByLang ?? -1;
		this.selectedSubtitleTrackId = this.subtitleTracks.some((t) => t.id === preferredSub)
			? preferredSub
			: -1;
	}

	/**
	 * Switches active container audio stream by cleanly replacing the active transcode/remux session
	 * at the current playback timestamp (`FR-STM-006`).
	 */
	async switchAudioTrack(streamIndex: number): Promise<void> {
		if (!this.mediaId || !this.versionId) return;
		if (streamIndex === this.selectedAudioTrackId && this.activeSession) return;

		const previousSessionId = this.activeSession?.id;
		const resumeAt = this.currentTime;
		const activeTitle = this.title;
		const activeSubtitle = this.subtitle;
		const currentSubId = this.selectedSubtitleTrackId;

		this.selectedAudioTrackId = streamIndex;
		const chosenAudio = this.audioTracks.find((t) => t.id === streamIndex);
		if (chosenAudio?.language && typeof window !== 'undefined' && window.localStorage) {
			this.preferredAudioLanguage = chosenAudio.language;
			window.localStorage.setItem(STORAGE_KEY_PREF_AUDIO, chosenAudio.language);
		}
		this.status = 'loading';

		try {
			const session = await streamingApi.startSession({
				media_id: this.mediaId,
				version_id: this.versionId,
				client_profile: this.detectClientProfile(),
				options: {
					selected_audio_index: streamIndex,
					selected_subtitle_index: currentSubId >= 0 ? currentSubId : undefined,
					server_upscale: this.serverUpscale || undefined
				},
				replace_session_id: previousSessionId,
				start_secs: resumeAt >= 2 ? resumeAt : undefined
			});
			this.title = activeTitle;
			this.subtitle = activeSubtitle;
			this.streamOffsetSecs = session.start_offset_secs ?? 0;
			this.currentTime = this.streamOffsetSecs > 0 ? this.streamOffsetSecs : resumeAt;
			this.activeSession = session;
			this.duration = session.duration_secs || this.duration;
			this.syncTracksFromSession(session, streamIndex, currentSubId >= 0 ? currentSubId : undefined);
			this.status = 'playing';
			toast.info('Audio Switched', `Playing audio stream #${streamIndex}`);
		} catch (err: unknown) {
			this.status = 'error';
			this.errorMessage = err instanceof Error ? err.message : String(err);
			toast.error('Failed to switch audio track: ' + this.errorMessage);
		}
	}

	/**
	 * Performs fast server-side keyframe seek (`-ss`) when scrubbing forward past encoded frontier
	 * or backward before the current transcode start offset.
	 */
	async seekTranscodeTo(targetSecs: number): Promise<void> {
		if (!this.mediaId || !this.versionId) return;

		const previousSessionId = this.activeSession?.id;
		const clamped = Math.max(0, Math.min(targetSecs, this.duration || targetSecs));
		const activeTitle = this.title;
		const activeSubtitle = this.subtitle;
		const currentAudioId = this.selectedAudioTrackId;
		const currentSubId = this.selectedSubtitleTrackId;

		this.status = 'buffering';
		this.currentTime = clamped;

		try {
			const session = await streamingApi.startSession({
				media_id: this.mediaId,
				version_id: this.versionId,
				client_profile: this.detectClientProfile(),
				options: {
					selected_audio_index: currentAudioId,
					selected_subtitle_index: currentSubId >= 0 ? currentSubId : undefined,
					server_upscale: this.serverUpscale || undefined
				},
				replace_session_id: previousSessionId,
				start_secs: clamped >= 0.5 ? clamped : undefined
			});
			this.title = activeTitle;
			this.subtitle = activeSubtitle;
			this.streamOffsetSecs = session.start_offset_secs ?? 0;
			this.currentTime = this.streamOffsetSecs;
			this.activeSession = session;
			this.duration = session.duration_secs || this.duration;
			this.syncTracksFromSession(
				session,
				currentAudioId,
				currentSubId >= 0 ? currentSubId : undefined
			);
			this.status = 'playing';
		} catch (err: unknown) {
			this.status = 'error';
			this.errorMessage = err instanceof Error ? err.message : String(err);
			toast.error('Seek failed: ' + this.errorMessage);
		}
	}

	/**
	 * Periodic 10s playback heartbeat loop (`FR-STM-003`, `FR-MED-007`).
	 */
	private startHeartbeats(): void {
		this.stopHeartbeats();
		this.heartbeatTimer = setInterval(() => {
			void this.sendHeartbeat();
		}, 10000);
	}

	private stopHeartbeats(): void {
		if (this.heartbeatTimer) {
			clearInterval(this.heartbeatTimer);
			this.heartbeatTimer = null;
		}
	}

	async sendHeartbeat(): Promise<void> {
		if (!this.activeSession || !this.mediaId) return;

		try {
			await streamingApi.sendHeartbeat(
				this.activeSession.id,
				this.currentTime,
				this.status === 'buffering'
			);

			// Also update watch history catalog
			await mediaApi.updateWatchProgress({
				media_id: this.mediaId,
				position_secs: Math.round(this.currentTime),
				duration_secs: Math.round(this.duration),
				selected_audio_stream: this.selectedAudioTrackId,
				selected_subtitle_stream:
					this.selectedSubtitleTrackId >= 0 ? this.selectedSubtitleTrackId : undefined,
				subtitle_enabled: this.selectedSubtitleTrackId >= 0
			});
		} catch {
			// Non-fatal transient heartbeat error
		}
	}

	/**
	 * Stops playback and cleans up streaming session on the host (`FR-STM-004`).
	 */
	async stopAndClose(): Promise<void> {
		this.stopHeartbeats();
		if (this.controlsTimer) clearTimeout(this.controlsTimer);

		const sessionId = this.activeSession?.id;
		const mediaId = this.mediaId;
		const finalPos = this.currentTime;
		const finalDur = this.duration;

		this.activeSession = null;
		this.mediaId = null;
		this.versionId = null;
		this.status = 'idle';
		this.title = '';
		this.subtitle = '';
		this.currentTime = 0;
		this.streamOffsetSecs = 0;
		this.duration = 0;
		this.activeQualityLabel = 'Auto';
		this.networkEstimateKbps = 0;
		this.bufferAheadSecs = 0;
		this.abrDowngradeCount = 0;
		this.audioTracks = [];
		this.subtitleTracks = [];
		this.selectedAudioTrackId = 0;
		this.selectedSubtitleTrackId = -1;
		this.activeQueueId = null;
		this.activeQueueName = '';
		this.activeQueueItems = [];

		if (sessionId) {
			try {
				await streamingApi.terminateSession(sessionId);
			} catch {
				// Ignore cleanup failures
			}
		}

		if (mediaId && finalDur > 0) {
			try {
				await mediaApi.updateWatchProgress({
					media_id: mediaId,
					position_secs: Math.round(finalPos),
					duration_secs: Math.round(finalDur)
				});
			} catch {
				// Ignore
			}
		}
	}

	/**
	 * Auto-hide controls after inactivity.
	 */
	resetControlsTimeout(): void {
		this.isControlsVisible = true;
		if (this.controlsTimer) clearTimeout(this.controlsTimer);
		if (this.status === 'playing') {
			this.controlsTimer = setTimeout(() => {
				this.isControlsVisible = false;
			}, 3500);
		}
	}

	/**
	 * Launches playback from an ordered custom playlist queue with auto-advance support (`Subphase 3.2.2`).
	 */
	async startPlaylistQueue(
		playlistId: string,
		playlistName: string,
		items: Array<{ mediaId: string; versionId?: string; title: string; subtitle: string; durationSecs: number }>,
		startIndex = 0
	): Promise<void> {
		if (!items || items.length === 0) return;
		const safeIdx = Math.max(0, Math.min(startIndex, items.length - 1));
		this.activeQueueId = playlistId;
		this.activeQueueName = playlistName;
		this.activeQueueItems = items;
		const target = items[safeIdx];
		await this.loadAndPlay(target.mediaId, target.versionId, target.title, target.subtitle);
	}

	clearPlaylistQueue(): void {
		this.activeQueueId = null;
		this.activeQueueName = '';
		this.activeQueueItems = [];
	}

	setQuality(index: number): void {
		this.selectedQualityIndex = index;
	}

	setAudioTrack(id: number): void {
		this.selectedAudioTrackId = id;
		const track = this.audioTracks.find((t) => t.id === id);
		if (track?.language && typeof window !== 'undefined' && window.localStorage) {
			this.preferredAudioLanguage = track.language;
			window.localStorage.setItem(STORAGE_KEY_PREF_AUDIO, track.language);
		}
	}

	setSubtitleTrack(id: number): void {
		this.selectedSubtitleTrackId = id;
		if (typeof window !== 'undefined' && window.localStorage) {
			if (id < 0) {
				this.preferredSubtitleLanguage = null;
				window.localStorage.removeItem(STORAGE_KEY_PREF_SUB);
			} else {
				const track = this.subtitleTracks.find((t) => t.id === id);
				if (track?.language) {
					this.preferredSubtitleLanguage = track.language;
					window.localStorage.setItem(STORAGE_KEY_PREF_SUB, track.language);
				}
			}
		}
	}

	setPlaybackRate(rate: number): void {
		const valid = [0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0].includes(rate) ? rate : 1.0;
		this.playbackRate = valid;
		if (typeof window !== 'undefined' && window.localStorage) {
			window.localStorage.setItem(STORAGE_KEY_PLAYER_RATE, String(valid));
		}
	}

	updateSubtitleStyle(partial: Partial<SubtitleStylePreferences>): void {
		this.subtitleStyle = { ...this.subtitleStyle, ...partial };
		if (typeof window !== 'undefined' && window.localStorage) {
			window.localStorage.setItem(STORAGE_KEY_SUBTITLE_PREFS, JSON.stringify(this.subtitleStyle));
		}
	}

	resetSubtitleStyle(): void {
		this.subtitleStyle = { ...DEFAULT_SUBTITLE_STYLE };
		if (typeof window !== 'undefined' && window.localStorage) {
			window.localStorage.setItem(STORAGE_KEY_SUBTITLE_PREFS, JSON.stringify(this.subtitleStyle));
		}
	}

	cycleUpscaleMode(): void {
		const order: UpscaleMode[] = ['auto', 'on', 'off'];
		const next = order[(order.indexOf(this.upscaleMode) + 1) % order.length];
		this.upscaleMode = next;
	}

	/**
	 * Toggles opt-in server-side FFmpeg upscaling and seamlessly restarts active transcode if needed.
	 */
	async toggleServerUpscale(): Promise<void> {
		this.serverUpscale = !this.serverUpscale;
		if (typeof window !== 'undefined' && window.localStorage) {
			window.localStorage.setItem(STORAGE_KEY_SERVER_UPSCALE, this.serverUpscale ? '1' : '0');
		}
		if (this.activeSession && this.activeSession.category !== 'DirectPlay') {
			await this.seekTranscodeTo(this.currentTime);
		}
	}

	/**
	 * Restores all persisted player preferences (skin, speed, track languages, subtitle styles).
	 */
	initPreferences(): void {
		if (typeof window === 'undefined' || !window.localStorage) return;
		this.serverUpscale = window.localStorage.getItem(STORAGE_KEY_SERVER_UPSCALE) === '1';
		const savedSkin = window.localStorage.getItem(STORAGE_KEY_PLAYER_SKIN) as PlayerSkin | null;
		if (savedSkin === 'cinema' || savedSkin === 'minimal' || savedSkin === 'theater') {
			this.skin = savedSkin;
		}
		const savedRate = Number(window.localStorage.getItem(STORAGE_KEY_PLAYER_RATE));
		if (Number.isFinite(savedRate) && savedRate >= 0.5 && savedRate <= 2.0) {
			this.playbackRate = savedRate;
		}
		const savedAudioLang = window.localStorage.getItem(STORAGE_KEY_PREF_AUDIO);
		if (savedAudioLang) this.preferredAudioLanguage = savedAudioLang;
		const savedSubLang = window.localStorage.getItem(STORAGE_KEY_PREF_SUB);
		if (savedSubLang) this.preferredSubtitleLanguage = savedSubLang;

		const rawSubPrefs = window.localStorage.getItem(STORAGE_KEY_SUBTITLE_PREFS);
		if (rawSubPrefs) {
			try {
				const parsed = JSON.parse(rawSubPrefs) as Partial<SubtitleStylePreferences>;
				this.subtitleStyle = {
					...DEFAULT_SUBTITLE_STYLE,
					...parsed
				};
			} catch {
				// Ignore malformed saved subtitle preferences
			}
		}
	}

	/**
	 * Backwards-compatible alias for skin preference initialization.
	 */
	initSkinPreferences(): void {
		this.initPreferences();
	}

	/**
	 * Selects and persists player viewing skin (`Cinema`, `Minimal`, `Theater`).
	 */
	setSkin(skin: PlayerSkin): void {
		this.skin = skin;
		if (typeof window !== 'undefined' && window.localStorage) {
			window.localStorage.setItem(STORAGE_KEY_PLAYER_SKIN, skin);
		}
	}

	cycleSkin(): void {
		const order: PlayerSkin[] = ['cinema', 'minimal', 'theater'];
		const next = order[(order.indexOf(this.skin) + 1) % order.length];
		this.setSkin(next);
	}
}

export const playerStore = new PlayerStore();
