/**
 * Reactive Svelte 5 player store and playback controller (`FR-STM-001`..`008`, `FR-MED-007`).
 */

import { streamingApi } from '../api/streaming';
import { mediaApi } from '../api/media';
import { wsClient } from '../api/ws';
import { mediaStore } from './media.svelte';
import { buildClientDeviceProfile, warmBrowserMediaProbe } from '../components/player/webCodecsProbe';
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
export type VideoAspectMode = 'contain' | 'cover' | 'fill';
export type VideoPresetId = 'original' | 'cinema' | 'vivid' | 'natural' | 'warm' | 'night' | 'swap_rb' | 'custom';

export interface VideoPictureSettings {
	preset: VideoPresetId;
	brightness: number; // 50..150 (100 = normal)
	contrast: number;   // 50..150 (100 = normal)
	saturation: number; // 0..200 (100 = normal)
	swapRedBlue: boolean;
}

export interface VideoPresetOption {
	id: VideoPresetId;
	label: string;
	description: string;
	brightness: number;
	contrast: number;
	saturation: number;
	swapRedBlue: boolean;
}

export const DEFAULT_PICTURE_SETTINGS: VideoPictureSettings = {
	preset: 'original',
	brightness: 100,
	contrast: 100,
	saturation: 100,
	swapRedBlue: false
};

export const VIDEO_PICTURE_PRESETS: VideoPresetOption[] = [
	{ id: 'original', label: 'Original', description: 'Unmodified source colors (zero filter overhead)', brightness: 100, contrast: 100, saturation: 100, swapRedBlue: false },
	{ id: 'cinema', label: 'Cinema', description: 'Balanced movie contrast & rich depth', brightness: 98, contrast: 108, saturation: 106, swapRedBlue: false },
	{ id: 'vivid', label: 'Vivid', description: 'Punchier colors & brighter highlights', brightness: 103, contrast: 112, saturation: 122, swapRedBlue: false },
	{ id: 'natural', label: 'Natural', description: 'Soft, accurate skin tones for long viewing', brightness: 100, contrast: 103, saturation: 96, swapRedBlue: false },
	{ id: 'warm', label: 'Warm', description: 'Reduces cool/blue cast gently', brightness: 101, contrast: 104, saturation: 108, swapRedBlue: false },
	{ id: 'night', label: 'Night', description: 'Lifts dark scenes for dim rooms', brightness: 114, contrast: 96, saturation: 95, swapRedBlue: false },
	{ id: 'swap_rb', label: 'Fix Blue/Red', description: 'Swaps Red & Blue channels for TV/WebView decoder bugs', brightness: 100, contrast: 100, saturation: 100, swapRedBlue: true }
];

export interface PlaybackHistoryEntry {
	mediaId: string;
	versionId?: string;
	title: string;
	subtitle: string;
	positionSecs: number;
}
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
const STORAGE_KEY_PICTURE_SETTINGS = 'umh_player_picture_settings';
const STORAGE_KEY_ASPECT_MODE = 'umh_player_aspect_mode';

function isLowResQualityLabel(label: string): boolean {
	return /(?:^|\s)(240p|360p|480p)(?:\s|$)/i.test(label);
}

const AUDIO_LANG_NAMES: Record<string, string> = {
	eng: 'English', en: 'English',
	hin: 'Hindi', hi: 'Hindi',
	tam: 'Tamil', ta: 'Tamil',
	tel: 'Telugu', te: 'Telugu',
	mal: 'Malayalam', ml: 'Malayalam',
	kan: 'Kannada', kn: 'Kannada',
	mar: 'Marathi', mr: 'Marathi',
	ben: 'Bengali', bn: 'Bengali',
	pan: 'Punjabi', pa: 'Punjabi',
	guj: 'Gujarati', gu: 'Gujarati',
	urd: 'Urdu', ur: 'Urdu',
	jpn: 'Japanese', ja: 'Japanese',
	kor: 'Korean', ko: 'Korean',
	spa: 'Spanish', es: 'Spanish',
	fra: 'French', fre: 'French', fr: 'French',
	deu: 'German', ger: 'German', de: 'German',
	ita: 'Italian', it: 'Italian',
	rus: 'Russian', ru: 'Russian',
	zho: 'Chinese', chi: 'Chinese', zh: 'Chinese',
	ara: 'Arabic', ar: 'Arabic',
	por: 'Portuguese', pt: 'Portuguese',
	und: 'Unknown'
};

function formatAudioLanguageName(lang?: string | null): string {
	if (!lang) return '';
	const key = lang.trim().toLowerCase();
	return AUDIO_LANG_NAMES[key] ?? lang.trim().toUpperCase();
}

function formatAudioCodecLabel(codec?: string | null): string {
	if (!codec) return '';
	const c = codec.trim().toLowerCase();
	if (c === 'eac3' || c === 'ec-3') return 'DD+';
	if (c === 'ac3') return 'DD';
	if (c === 'truehd') return 'TrueHD';
	if (c === 'dca' || c === 'dts') return 'DTS';
	return codec.toUpperCase();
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
	pictureSettings = $state<VideoPictureSettings>({ ...DEFAULT_PICTURE_SETTINGS });
	aspectMode = $state<VideoAspectMode>('contain');
	isLooping = $state<boolean>(false);
	playbackHistory = $state<PlaybackHistoryEntry[]>([]);

	private heartbeatTimer: ReturnType<typeof setInterval> | null = null;
	private controlsTimer: ReturnType<typeof setTimeout> | null = null;

	videoFilterCss = $derived.by(() => {
		const parts: string[] = [];
		if (this.pictureSettings.swapRedBlue) {
			parts.push('url(#umh-swap-rb)');
		} else if (this.isUpscaleActive) {
			parts.push('url(#umh-cas-upscale)');
		}
		if (this.pictureSettings.brightness !== 100) {
			parts.push(`brightness(${(this.pictureSettings.brightness / 100).toFixed(2)})`);
		}
		if (this.pictureSettings.contrast !== 100) {
			parts.push(`contrast(${(this.pictureSettings.contrast / 100).toFixed(2)})`);
		} else if (this.isUpscaleActive && !this.pictureSettings.swapRedBlue) {
			parts.push('contrast(1.04)');
		}
		if (this.pictureSettings.saturation !== 100) {
			parts.push(`saturate(${(this.pictureSettings.saturation / 100).toFixed(2)})`);
		} else if (this.isUpscaleActive && !this.pictureSettings.swapRedBlue) {
			parts.push('saturate(1.04)');
		}
		return parts.length > 0 ? parts.join(' ') : 'none';
	});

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
		if (!conn) return 6_000_000;
		if (conn.saveData || conn.effectiveType === 'slow-2g' || conn.effectiveType === '2g') {
			return 350_000;
		}
		if (conn.effectiveType === '3g' || (conn.rtt && conn.rtt > 350)) {
			return 900_000;
		}
		if (conn.downlink && conn.downlink > 0) {
			return Math.max(350_000, Math.round(conn.downlink * 700_000));
		}
		return 6_000_000;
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
			return { backBufferLength: 30, maxBufferLength: 24, maxMaxBufferLength: 48 };
		}
		const conn = (navigator as unknown as {
			connection?: { downlink?: number; rtt?: number; effectiveType?: string; saveData?: boolean };
		}).connection;
		if (!conn) {
			return { backBufferLength: 30, maxBufferLength: 24, maxMaxBufferLength: 48 };
		}
		if (conn.saveData || conn.effectiveType === 'slow-2g' || conn.effectiveType === '2g') {
			return { backBufferLength: 20, maxBufferLength: 14, maxMaxBufferLength: 30 };
		}
		if (conn.effectiveType === '3g' || (conn.rtt && conn.rtt > 300)) {
			return { backBufferLength: 30, maxBufferLength: 24, maxMaxBufferLength: 48 };
		}
		if ((conn.downlink && conn.downlink >= 8) || conn.effectiveType === '4g') {
			return { backBufferLength: 30, maxBufferLength: 42, maxMaxBufferLength: 56 };
		}
		return { backBufferLength: 30, maxBufferLength: 24, maxMaxBufferLength: 48 };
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
	 * Detects browser client capabilities into a ClientDeviceProfile using
	 * WebCodecs, MediaCapabilities, and MSE/HTMLMediaElement CMAF probing.
	 */
	detectClientProfile(): ClientDeviceProfile {
		return buildClientDeviceProfile();
	}

	/**
	 * Initializes and establishes a new playback session (`FR-STM-001`, `FR-STM-002`).
	 */
	async loadAndPlay(
		mediaId: string,
		versionId?: string,
		title = '',
		subtitle = '',
		options?: { recordHistory?: boolean; overrideStartSecs?: number }
	): Promise<void> {
		if (options?.recordHistory !== false && this.mediaId && this.mediaId !== mediaId) {
			const prevEntry: PlaybackHistoryEntry = {
				mediaId: this.mediaId,
				versionId: this.versionId ?? undefined,
				title: this.title,
				subtitle: this.subtitle,
				positionSecs: this.currentTime
			};
			this.playbackHistory = [...this.playbackHistory.slice(-14), prevEntry];
		}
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
			if (options?.overrideStartSecs !== undefined && options.overrideStartSecs >= 0) {
				resumePosition = options.overrideStartSecs;
				this.currentTime = options.overrideStartSecs;
			} else {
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
			}

			await warmBrowserMediaProbe().catch(() => {});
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
			const langName = formatAudioLanguageName(a.language);
			const langCode = a.language ? a.language.toUpperCase() : undefined;
			const codecLabel = formatAudioCodecLabel(a.codec);
			const primaryTitle = a.title?.trim() || langName || undefined;
			const parts = [
				primaryTitle,
				langCode && primaryTitle !== langCode ? langCode : undefined,
				codecLabel || undefined,
				a.channels || undefined
			].filter(Boolean);
			const baseLabel = parts.length > 0 ? parts.join(' • ') : `Track ${idx + 1}`;
			return {
				id: a.stream_index,
				label: a.is_default ? `${baseLabel} (Default)` : baseLabel,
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

			wsClient.sendPlaybackHeartbeat(
				this.activeSession.id,
				this.currentTime,
				this.duration,
				this.status === 'paused' ? 'Paused' : 'Playing'
			);

			// Also update watch history catalog and optimistic local Continue Watching state
			const updated = await mediaApi.updateWatchProgress({
				media_id: this.mediaId,
				position_secs: Math.round(this.currentTime),
				duration_secs: Math.round(this.duration),
				selected_audio_stream: this.selectedAudioTrackId,
				selected_subtitle_stream:
					this.selectedSubtitleTrackId >= 0 ? this.selectedSubtitleTrackId : undefined,
				subtitle_enabled: this.selectedSubtitleTrackId >= 0
			});
			mediaStore.applyWatchProgressDelta(updated);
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
			wsClient.sendPlaybackHeartbeat(
				sessionId ?? mediaId,
				finalPos,
				finalDur,
				'Paused'
			);
			try {
				const updated = await mediaApi.updateWatchProgress({
					media_id: mediaId,
					position_secs: Math.round(finalPos),
					duration_secs: Math.round(finalDur)
				});
				mediaStore.applyWatchProgressDelta(updated);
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

		const rawPic = window.localStorage.getItem(STORAGE_KEY_PICTURE_SETTINGS);
		if (rawPic) {
			try {
				const parsed = JSON.parse(rawPic) as Partial<VideoPictureSettings>;
				this.pictureSettings = {
					...DEFAULT_PICTURE_SETTINGS,
					...parsed
				};
			} catch {
				// Ignore malformed saved picture settings
			}
		}

		const savedAspect = window.localStorage.getItem(STORAGE_KEY_ASPECT_MODE) as VideoAspectMode | null;
		if (savedAspect === 'contain' || savedAspect === 'cover' || savedAspect === 'fill') {
			this.aspectMode = savedAspect;
		}
	}

	/**
	 * Applies a named video picture preset and persists it to localStorage.
	 */
	applyPicturePreset(presetId: VideoPresetId): void {
		const found = VIDEO_PICTURE_PRESETS.find((p) => p.id === presetId);
		if (!found) return;
		this.pictureSettings = {
			preset: found.id,
			brightness: found.brightness,
			contrast: found.contrast,
			saturation: found.saturation,
			swapRedBlue: found.swapRedBlue
		};
		this.persistPictureSettings();
	}

	updatePictureSettings(partial: Partial<VideoPictureSettings>): void {
		this.pictureSettings = {
			...this.pictureSettings,
			...partial,
			preset: partial.preset ?? 'custom'
		};
		this.persistPictureSettings();
	}

	resetPictureSettings(): void {
		this.pictureSettings = { ...DEFAULT_PICTURE_SETTINGS };
		this.persistPictureSettings();
	}

	private persistPictureSettings(): void {
		if (typeof window !== 'undefined' && window.localStorage) {
			window.localStorage.setItem(STORAGE_KEY_PICTURE_SETTINGS, JSON.stringify(this.pictureSettings));
		}
	}

	cycleAspectMode(): void {
		const order: VideoAspectMode[] = ['contain', 'cover', 'fill'];
		this.aspectMode = order[(order.indexOf(this.aspectMode) + 1) % order.length];
		if (typeof window !== 'undefined' && window.localStorage) {
			window.localStorage.setItem(STORAGE_KEY_ASPECT_MODE, this.aspectMode);
		}
	}

	toggleLoop(): void {
		this.isLooping = !this.isLooping;
	}

	async goBackToPreviousVideo(): Promise<boolean> {
		if (this.playbackHistory.length === 0) return false;
		const prev = this.playbackHistory[this.playbackHistory.length - 1];
		this.playbackHistory = this.playbackHistory.slice(0, -1);
		await this.loadAndPlay(prev.mediaId, prev.versionId, prev.title, prev.subtitle, {
			recordHistory: false,
			overrideStartSecs: prev.positionSecs
		});
		return true;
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
