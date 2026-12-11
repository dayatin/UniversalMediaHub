/**
 * System and Health API Endpoints.
 * Conforms to FR-HOST-001, FR-HOST-002, NFR-PERF-001.
 */

import { api } from './client';
import type {
	ApplyTailscaleResponse,
	HealthStatus,
	PingResponse,
	RemoteAccessStatus,
	SystemInfo
} from '$lib/types/system';

export const systemApi = {
	/**
	 * Retrieves detailed system and host daemon information.
	 */
	getInfo(): Promise<SystemInfo> {
		return api.get<SystemInfo>('/api/v1/system/info');
	},

	/**
	 * Probes system latency with a lightweight ping/pong check.
	 */
	ping(): Promise<PingResponse> {
		return api.get<PingResponse>('/api/v1/system/ping');
	},

	/**
	 * Probes top-level system health and database connectivity.
	 */
	getHealth(): Promise<HealthStatus> {
		return api.get<HealthStatus>('/health');
	},

	/**
	 * Fetches host LAN, Tailscale MagicDNS, and canonical Hub domain diagnostics (Admin).
	 */
	getRemoteAccess(): Promise<RemoteAccessStatus> {
		return api.get<RemoteAccessStatus>('/api/v1/system/remote-access');
	},

	/**
	 * Saves the canonical Hub domain URL used across QR pairing links and federation (SuperAdmin).
	 */
	updateRemoteAccess(
		publicUrl: string,
		preferredMode?: string,
		allowedWebOrigins?: string[]
	): Promise<RemoteAccessStatus> {
		return api.put<RemoteAccessStatus>('/api/v1/admin/remote-access', {
			public_url: publicUrl,
			preferred_mode: preferredMode,
			allowed_web_origins: allowedWebOrigins
		});
	},

	/**
	 * Attempts to configure `tailscale serve --bg <port>` automatically on the host (SuperAdmin).
	 */
	applyTailscaleServe(): Promise<ApplyTailscaleResponse> {
		return api.post<ApplyTailscaleResponse>('/api/v1/admin/remote-access/apply-tailscale', {});
	}
};
