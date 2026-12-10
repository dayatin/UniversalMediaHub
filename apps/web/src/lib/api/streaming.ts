/**
 * Typed REST API client for Streaming Sessions and ABR Playback (`FR-STM-001`..`008`).
 */

import { api } from './client';
import type {
	EvaluateDecisionRequest,
	EvaluateDecisionResponse,
	StartSessionRequest,
	StreamingSession,
	StreamingCapabilities,
	HeartbeatResponse
} from '../types/streaming';

export class StreamingApi {
	/**
	 * Queries host hardware acceleration, segment cache, and upscaling capabilities.
	 */
	async getCapabilities(): Promise<StreamingCapabilities> {
		return api.get<StreamingCapabilities>('/api/v1/streaming/capabilities');
	}

	/**
	 * Evaluates the 4-stage decision cascade without starting an active session (`FR-STM-001`).
	 */
	async evaluateDecision(req: EvaluateDecisionRequest): Promise<EvaluateDecisionResponse> {
		return api.post<EvaluateDecisionResponse>('/api/v1/streaming/decision', req);
	}

	/**
	 * Creates a new streaming session on the host daemon (`FR-STM-002`, `FR-STM-005`).
	 */
	async startSession(req: StartSessionRequest): Promise<StreamingSession> {
		const cp = req.client_profile as unknown as Record<string, unknown>;
		const payload =
			cp && typeof cp.platform === 'string'
				? req
				: {
						media_id: req.media_id,
						version_id: req.version_id,
						client_profile: {
							client_id: 'web-browser',
							platform: 'WebChrome',
							supported_containers: ['mp4', 'webm'],
							supported_video_codecs: [
								...(req.client_profile.supports_h264 ? ['h264'] : []),
								...(req.client_profile.supports_vp9 ? ['vp9'] : []),
								...(req.client_profile.supports_av1 ? ['av1'] : []),
								...(req.client_profile.supports_hevc ? ['hevc'] : [])
							],
							supported_audio_codecs: req.client_profile.audio_codecs?.length
								? req.client_profile.audio_codecs
								: ['Aac', 'Opus', 'Mp3'],
							supported_subtitle_codecs: ['WebVtt'],
							supported_hdr_formats: [],
							max_resolution: 'Res2160p_4K',
							max_bitrate_kbps: req.options?.max_bitrate_kbps ?? null,
							max_audio_channels: 'Stereo'
						},
						options: {
							selected_audio_index: req.options?.selected_audio_index ?? null,
							selected_subtitle_index: req.options?.selected_subtitle_index ?? null,
							bandwidth_limit_kbps: req.options?.max_bitrate_kbps ?? null,
							has_gpu_accel: false,
							force_transcode: req.options?.force_transcode ?? false,
							server_upscale: req.options?.server_upscale ?? false
						},
						duration_secs: req.duration_secs ?? null,
						replace_session_id: req.replace_session_id ?? null,
						start_secs: req.start_secs ?? null
					};

		const raw = (await api.post<Record<string, any>>('/api/v1/streaming/sessions', payload)) ?? {};
		const decision = raw.decision as Record<string, unknown> | undefined;
		let category: StreamingSession['category'] = raw.category ?? 'DirectPlay';
		if (!raw.category && decision && typeof decision === 'object') {
			if ('DirectPlay' in decision) category = 'DirectPlay';
			else if ('DirectStream' in decision) category = 'Remux';
			else if ('AudioTranscode' in decision) category = 'AudioTranscode';
			else if ('FullTranscode' in decision) category = 'FullTranscode';
			else if ('Prohibited' in decision) category = 'Prohibited';
		}

		return {
			id: raw.id ?? raw.session_id,
			media_id: raw.media_id ?? req.media_id,
			version_id: raw.version_id ?? req.version_id,
			category,
			effective_bitrate_kbps: raw.effective_bitrate_kbps ?? raw.bitrate_kbps ?? 0,
			duration_secs: raw.duration_secs ?? req.duration_secs ?? 0,
			current_position_secs: raw.current_position_secs ?? 0,
			started_at: raw.started_at ?? new Date().toISOString(),
			last_heartbeat_at: raw.last_heartbeat_at ?? new Date().toISOString(),
			master_playlist_url: raw.master_playlist_url ?? '',
			audio_streams: raw.audio_streams ?? [],
			subtitle_streams: raw.subtitle_streams ?? [],
			selected_audio_index: raw.selected_audio_index ?? null,
			selected_subtitle_index: raw.selected_subtitle_index ?? null,
			start_offset_secs: raw.start_offset_secs ?? 0
		};
	}

	/**
	 * Lists active streaming sessions.
	 */
	async listSessions(): Promise<StreamingSession[]> {
		return api.get<StreamingSession[]>('/api/v1/streaming/sessions');
	}

	/**
	 * Retrieves streaming session details by ID.
	 */
	async getSession(id: string): Promise<StreamingSession> {
		return api.get<StreamingSession>(`/api/v1/streaming/sessions/${encodeURIComponent(id)}`);
	}

	/**
	 * Terminates an active streaming session, releasing transcode slots and scratch storage (`FR-STM-004`).
	 */
	async terminateSession(id: string): Promise<void> {
		await api.delete<void>(`/api/v1/streaming/sessions/${encodeURIComponent(id)}`);
	}

	/**
	 * Sends a playback heartbeat (10s interval) updating watch history position and active leases (`FR-STM-003`).
	 */
	async sendHeartbeat(
		sessionId: string,
		positionSecs: number,
		buffering = false
	): Promise<HeartbeatResponse> {
		return api.post<HeartbeatResponse>(
			`/api/v1/streaming/sessions/${encodeURIComponent(sessionId)}/heartbeat`,
			{
				position_secs: Math.round(positionSecs),
				is_paused: buffering
			}
		);
	}

	/**
	 * Constructs the absolute URL for the HLS Master Playlist (`FR-STM-002`).
	 */
	getMasterPlaylistUrl(sessionId: string): string {
		const base = api.getBaseUrl();
		const path = `/api/v1/streaming/hls/${encodeURIComponent(sessionId)}/master.m3u8`;
		const token = api.getAccessToken();
		return token ? `${base}${path}?token=${encodeURIComponent(token)}` : `${base}${path}`;
	}

	/**
	 * Constructs the URL for Direct Play / Progressive stream (`FR-STM-001`).
	 */
	getDirectStreamUrl(mediaId: string, versionId: string): string {
		const base = api.getBaseUrl();
		const path = `/api/v1/streaming/direct/${encodeURIComponent(mediaId)}/${encodeURIComponent(versionId)}`;
		const token = api.getAccessToken();
		return token ? `${base}${path}?token=${encodeURIComponent(token)}` : `${base}${path}`;
	}

	/**
	 * Constructs the WebVTT subtitle track URL (`FR-STM-006`).
	 */
	getSubtitleUrl(mediaId: string, streamIndex: number): string {
		const base = api.getBaseUrl();
		const path = `/api/v1/streaming/subtitles/${encodeURIComponent(mediaId)}/${streamIndex}`;
		const token = api.getAccessToken();
		return token ? `${base}${path}?token=${encodeURIComponent(token)}` : `${base}${path}`;
	}

	/**
	 * Quantizes timestamp into discrete trickplay bucket and constructs preview frame URL.
	 */
	getTrickplayUrl(mediaId: string, timeSecs: number, intervalSecs = 5): string {
		const step = Math.min(Math.max(2, Math.round(intervalSecs)), 30);
		const safeSecs = Number.isFinite(timeSecs) && timeSecs > 0 ? timeSecs : 0;
		const bucket = Math.floor(safeSecs / step) * step;
		const base = api.getBaseUrl();
		const path = `/api/v1/streaming/trickplay/${encodeURIComponent(mediaId)}`;
		const token = api.getAccessToken();
		const qs = new URLSearchParams({ t: String(bucket), interval: String(step) });
		if (token) qs.set('token', token);
		return `${base}${path}?${qs.toString()}`;
	}

	/**
	 * Constructs WebVTT trickplay cues index URL for a media item.
	 */
	getTrickplayCuesUrl(mediaId: string, intervalSecs = 5): string {
		const step = Math.min(Math.max(2, Math.round(intervalSecs)), 30);
		const base = api.getBaseUrl();
		const path = `/api/v1/streaming/trickplay/${encodeURIComponent(mediaId)}/cues.vtt`;
		const token = api.getAccessToken();
		const qs = new URLSearchParams({ interval: String(step) });
		if (token) qs.set('token', token);
		return `${base}${path}?${qs.toString()}`;
	}
}

export const streamingApi = new StreamingApi();
