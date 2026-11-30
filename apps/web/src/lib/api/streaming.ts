/**
 * Typed REST API client for Streaming Sessions and ABR Playback (`FR-STM-001`..`008`).
 */

import { api } from './client';
import type {
	EvaluateDecisionRequest,
	EvaluateDecisionResponse,
	StartSessionRequest,
	StreamingSession,
	HeartbeatResponse
} from '../types/streaming';

export class StreamingApi {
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
		return api.post<StreamingSession>('/api/v1/streaming/sessions', req);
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
				buffering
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
}

export const streamingApi = new StreamingApi();
