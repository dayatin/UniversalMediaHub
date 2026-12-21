import { api } from './client';

export interface ActiveTransportDiagnostic {
	endpoint: string;
	kind: string;
	rtt_ms: number;
}

export interface NetworkDiagnosticsResponse {
	active_transport: ActiveTransportDiagnostic | null;
	roaming_events: number;
	total_probes: number;
	last_probe_epoch_ms: number | null;
	fallback_order: string[];
}

export interface ProbeNetworkResponse {
	selected: ActiveTransportDiagnostic | null;
	attempts: Array<{
		endpoint: string;
		kind: string;
		reachable: boolean;
		rtt_ms: number | null;
		error: string | null;
	}>;
}

export async function getNetworkDiagnostics(): Promise<NetworkDiagnosticsResponse> {
	return api.get<NetworkDiagnosticsResponse>('/api/v1/network/diagnostics');
}

export async function probeNetworkEndpoints(endpoints: string[]): Promise<ProbeNetworkResponse> {
	return api.post<ProbeNetworkResponse>('/api/v1/network/probe', { endpoints });
}
