/**
 * TypeScript domain contracts for LAN Cast, Smart TV Discovery, Playback Handover & Remote Control (`FR-NET-003`, `FR-CAST-001`, `FR-CAST-002`).
 */

export type CastProtocol = 'chromecast' | 'android_tv' | 'dlna' | 'airplay' | 'umh_receiver';

export type CastPlaybackState = 'Idle' | 'Buffering' | 'Playing' | 'Paused' | 'Stopped';

export type CastControlCommand =
	| 'play'
	| 'pause'
	| 'toggle_play_pause'
	| 'seek'
	| 'set_volume'
	| 'toggle_mute'
	| 'stop';

export interface CastTarget {
	id: string;
	name: string;
	model: string | null;
	manufacturer: string | null;
	protocol: CastProtocol;
	host: string;
	port: number;
	location_url: string | null;
	control_url: string | null;
	discovery_source: 'mdns' | 'ssdp' | 'manual' | string;
	capabilities: string[];
	is_online: boolean;
	last_seen_epoch_secs: number;
}

export interface RegisterCastTargetRequest {
	name: string;
	host: string;
	port?: number;
	protocol: CastProtocol;
	model?: string;
	location_url?: string;
}

export interface DiscoverCastResponse {
	targets: CastTarget[];
	scanned_protocols: string[];
	scan_duration_ms: number;
}

export interface HandoverCastRequest {
	target_id: string;
	media_id: string;
	version_id?: string;
	title?: string;
	subtitle?: string;
	position_secs?: number;
	duration_secs?: number;
	host_base_url?: string;
	stream_session_id?: string;
	auto_play?: boolean;
}

export interface CastControlRequest {
	command: CastControlCommand;
	position_secs?: number;
	volume?: number;
	is_muted?: boolean;
}

export interface CastSessionState {
	cast_session_id: string;
	target_id: string;
	target_name: string;
	protocol: CastProtocol | string;
	account_id: string;
	media_id: string;
	version_id: string;
	title: string;
	subtitle: string;
	stream_url: string;
	playback_state: CastPlaybackState | string;
	position_secs: number;
	duration_secs: number;
	volume: number;
	is_muted: boolean;
	transport_status: string;
	updated_epoch_secs: number;
}

export interface CastProtocolMeta {
	label: string;
	badge: string;
	defaultPort: number;
}

export const CAST_PROTOCOL_META: Record<CastProtocol, CastProtocolMeta> = {
	chromecast: { label: 'Chromecast', badge: 'Cast', defaultPort: 8009 },
	android_tv: { label: 'Android TV / Google TV', badge: 'Google TV', defaultPort: 6466 },
	dlna: { label: 'DLNA / Smart TV', badge: 'DLNA', defaultPort: 1900 },
	airplay: { label: 'AirPlay', badge: 'AirPlay', defaultPort: 7000 },
	umh_receiver: { label: 'UMH Receiver', badge: 'UMH', defaultPort: 8080 }
};

export function formatCastTime(secs: number): string {
	if (!Number.isFinite(secs) || secs < 0) return '00:00';
	const h = Math.floor(secs / 3600);
	const m = Math.floor((secs % 3600) / 60);
	const s = Math.floor(secs % 60);
	return h > 0
		? `${h}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`
		: `${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`;
}
