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

	private heartbeatTimer: ReturnType<typeof setInterval> | null = null;
	private controlsTimer: ReturnType<typeof setTimeout> | null = null;

	// Progress ratio (0.0 to 1.0)
	progressRatio = $derived.by(() => {
		if (this.duration <= 0) return 0;
		return Math.min(Math.max(this.currentTime / this.duration, 0), 1);
	});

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
		this.stopHeartbeats();
		this.status = 'loading';
		this.mediaId = mediaId;
		this.versionId = versionId ?? 'default';
		this.title = title;
		this.subtitle = subtitle;
		this.errorMessage = '';
		this.currentTime = 0;

		try {
			// Check existing watch history progress for resume bookmarking
			try {
				const progress = await mediaApi.getWatchProgress(mediaId);
				if (progress && progress.position_secs > 0 && progress.state === 'InProgress') {
					this.currentTime = progress.position_secs;
				}
			} catch {
				// No prior watch history; start from 0
			}

			const clientProfile = this.detectClientProfile();
			const session = await streamingApi.startSession({
				media_id: mediaId,
				version_id: this.versionId,
				client_profile: clientProfile
			});

			this.activeSession = session;
			this.duration = session.duration_secs || 0;
			this.status = 'playing';

			// Start 10-second periodic heartbeat loop (FR-STM-003)
			this.startHeartbeats();
		} catch (err: unknown) {
			this.status = 'error';
			this.errorMessage = err instanceof Error ? err.message : String(err);
			toast.error('Playback Error: ' + this.errorMessage);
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
		this.duration = 0;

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
}

export const playerStore = new PlayerStore();
