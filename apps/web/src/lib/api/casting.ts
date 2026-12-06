/**
 * Typed REST API client for LAN Cast Discovery, Remote Playback Handover & Transport Control (`FR-NET-003`, `FR-CAST-001`, `FR-CAST-002`).
 */

import { api } from './client';
import type {
	CastControlRequest,
	CastSessionState,
	CastTarget,
	DiscoverCastResponse,
	HandoverCastRequest,
	RegisterCastTargetRequest
} from '../types/casting';

export class CastingApi {
	async listTargets(): Promise<CastTarget[]> {
		return api.get<CastTarget[]>('/api/v1/cast/targets');
	}

	async discoverLan(timeoutMs = 650): Promise<DiscoverCastResponse> {
		return api.post<DiscoverCastResponse>('/api/v1/cast/discover', {
			timeout_ms: timeoutMs
		});
	}

	async registerManualTarget(req: RegisterCastTargetRequest): Promise<CastTarget> {
		return api.post<CastTarget>('/api/v1/cast/targets', req);
	}

	async removeTarget(id: string): Promise<{ removed: boolean; id: string }> {
		return api.delete<{ removed: boolean; id: string }>(
			`/api/v1/cast/targets/${encodeURIComponent(id)}`
		);
	}

	async handoverPlayback(req: HandoverCastRequest): Promise<CastSessionState> {
		return api.post<CastSessionState>('/api/v1/cast/handover', req);
	}

	async listCastSessions(): Promise<CastSessionState[]> {
		return api.get<CastSessionState[]>('/api/v1/cast/sessions');
	}

	async getCastSession(sessionId: string): Promise<CastSessionState> {
		return api.get<CastSessionState>(`/api/v1/cast/sessions/${encodeURIComponent(sessionId)}`);
	}

	async controlCastSession(
		sessionId: string,
		req: CastControlRequest
	): Promise<CastSessionState> {
		return api.post<CastSessionState>(
			`/api/v1/cast/sessions/${encodeURIComponent(sessionId)}/control`,
			req
		);
	}

	async stopCastSession(sessionId: string): Promise<CastSessionState> {
		return api.delete<CastSessionState>(
			`/api/v1/cast/sessions/${encodeURIComponent(sessionId)}`
		);
	}
}

export const castingApi = new CastingApi();
