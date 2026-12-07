/**
 * Reactive Svelte 5 player store and playback controller (`FR-STM-001`..`008`, `FR-MED-007`).
 */

import { streamingApi } from '../api/streaming';
import { mediaApi } from '../api/media';
import { toast } from './toast.svelte';
import type {
	StreamingSession,
	ClientDeviceProfile,
	QualityLevel,
	TrackOption
} from '../types/streaming';

export type PlayerStatus = 'idle' | 'loading' | 'playing' | 'paused' | 'buffering' | 'ended' | 'error';
export type UpscaleMode = 'auto' | 'on' | 'off';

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
	streamOffsetSecs = $state<number>(0);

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
			const session = await streamingApi.startSession({
				media_id: mediaId,
				version_id: this.versionId,
				client_profile: clientProfile,
				options:
					savedAudioStream !== undefined || savedSubtitleStream !== undefined
						? {
								selected_audio_index: savedAudioStream,
								selected_subtitle_index: savedSubtitleStream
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

		const preferredAudio =
			session.selected_audio_index ??
			savedAudioStream ??
			this.audioTracks.find((t) => t.isDefault)?.id ??
			this.audioTracks[0]?.id ??
			0;
		this.selectedAudioTrackId = preferredAudio;

		const preferredSub = session.selected_subtitle_index ?? savedSubtitleStream ?? -1;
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
		this.status = 'loading';

		try {
			const session = await streamingApi.startSession({
				media_id: this.mediaId,
				version_id: this.versionId,
				client_profile: this.detectClientProfile(),
				options: {
					selected_audio_index: streamIndex,
					selected_subtitle_index: currentSubId >= 0 ? currentSubId : undefined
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
					selected_subtitle_index: currentSubId >= 0 ? currentSubId : undefined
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

	setQuality(index: number): void {
		this.selectedQualityIndex = index;
	}

	setAudioTrack(id: number): void {
		this.selectedAudioTrackId = id;
	}

	setSubtitleTrack(id: number): void {
		this.selectedSubtitleTrackId = id;
	}

	cycleUpscaleMode(): void {
		const order: UpscaleMode[] = ['auto', 'on', 'off'];
		const next = order[(order.indexOf(this.upscaleMode) + 1) % order.length];
		this.upscaleMode = next;
	}
}

export const playerStore = new PlayerStore();
