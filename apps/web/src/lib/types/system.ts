/**
 * System and Health Domain Types for Universal Media Hub (UMH).
 * Conforms to FR-HOST-001, FR-HOST-002, NFR-PERF-001.
 */

export interface SystemCapabilities {
	ffmpeg_available: boolean;
	hwaccel_support: string[];
	transcode_scratch_available_bytes: number;
	ai_enabled: boolean;
}

export interface SystemInfo {
	name?: string;
	node_id?: string;
	node_role: string;
	version: string;
	release_version?: string;
	os?: string;
	arch?: string;
	os_family?: string;
	cpu_cores?: number;
	total_memory_bytes?: number;
	uptime_secs?: number;
	capabilities: SystemCapabilities;
}

export interface HealthStatus {
	status: 'healthy' | 'degraded' | 'unhealthy';
	node_role: string;
	visual_fingerprint: string;
	version: string;
	database: string;
	uptime_secs: number;
}

export interface PingResponse {
	pong: boolean;
	timestamp: string;
}

export interface TailscaleDiagnostics {
	installed: boolean;
	running: boolean;
	backend_state: string;
	dns_name?: string | null;
	tailscale_ip?: string | null;
	https_certs_enabled: boolean;
	serve_active: boolean;
	recommended_url?: string | null;
	admin_dns_url: string;
	health_warnings: string[];
}

export interface RemoteAccessStatus {
	canonical_url: string;
	preferred_mode: string;
	bind_addr: string;
	is_lan_exposed: boolean;
	lan_url?: string | null;
	localhost_url: string;
	tailscale: TailscaleDiagnostics;
	relay_enabled: boolean;
	relay_url?: string | null;
	recommended_client_url: string;
	allowed_web_origins?: string[];
	setup_steps: string[];
}

export interface ApplyTailscaleResponse {
	applied: boolean;
	command: string;
	message: string;
	status: RemoteAccessStatus;
}
