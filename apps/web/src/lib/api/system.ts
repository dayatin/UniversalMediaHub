/**
 * System and Health API Endpoints.
 * Conforms to FR-HOST-001, FR-HOST-002, NFR-PERF-001.
 */

import { api } from './client';
import type { HealthStatus, PingResponse, SystemInfo } from '$lib/types/system';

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
	}
};
