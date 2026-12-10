/**
 * Domain contracts for Web Video Player, HLS Streaming, and Playback Decisions (`FR-STM-001`..`008`).
 */

import type { AudioStreamSummary, SubtitleStreamSummary } from './media';

export interface ClientDeviceProfile {
	supports_hevc: boolean;
	supports_av1: boolean;
	supports_vp9: boolean;
	supports_h264: boolean;
	max_resolution: string;
	audio_codecs: string[];
	display_width: number;
	display_height: number;
	is_hdr_capable: boolean;
}

export interface PlaybackRequestOptions {
	max_bitrate_kbps?: number;
	max_resolution?: string;
	preferred_audio_language?: string;
	preferred_subtitle_language?: string;
	selected_audio_index?: number;
	selected_subtitle_index?: number;
	force_transcode?: boolean;
	direct_play_only?: boolean;
	server_upscale?: boolean;
}

export interface SegmentCacheTelemetry {
	max_bytes: number;
	current_bytes: number;
	entry_count: number;
	hits: number;
	misses: number;
	evictions: number;
}

export interface StreamingCapabilities {
	preferred_engine: string;
	h264_encoder: string;
	hevc_encoder: string;
	has_gpu_acceleration: boolean;
	available_engines: string[];
	max_concurrent_transcodes: number;
	active_transcodes: number;
	prefer_cpu_override: boolean;
	upscaling: {
		client_shader_supported: boolean;
		server_ai_upscaling: string;
		recommended_mode: string;
	};
	segment_cache: SegmentCacheTelemetry;
	gpu_fallback_count: number;
}

export type StreamingCategory =
	| 'DirectPlay'
	| 'Remux'
	| 'AudioTranscode'
	| 'FullTranscode'
	| 'Prohibited';

export interface EvaluateDecisionRequest {
	client_profile: ClientDeviceProfile;
	media_version: {
		version_id: string;
		file_id: string;
		host_id: string;
		resolution: string;
		width: number;
		height: number;
		video_codec: string;
		bitrate_kbps: number;
		hdr: string;
		frame_rate: number;
		audio_streams: Array<{
			stream_index: number;
			codec: string;
			channels: string;
			language?: string | null;
		}>;
		subtitle_streams: Array<{
			stream_index: number;
			codec: string;
			language?: string | null;
			is_external: boolean;
		}>;
	};
	options?: PlaybackRequestOptions;
}

export interface EvaluateDecisionResponse {
	category: StreamingCategory;
	consumes_transcode_slot: boolean;
	is_direct_play: boolean;
	is_remux: boolean;
	is_audio_transcode: boolean;
	is_full_transcode: boolean;
	effective_bitrate_kbps: number;
	decision: unknown;
}

export interface StartSessionRequest {
	media_id: string;
	version_id: string;
	client_profile: ClientDeviceProfile;
	options?: PlaybackRequestOptions;
	duration_secs?: number;
	replace_session_id?: string;
	start_secs?: number;
}

export interface StreamingSession {
	id: string;
	media_id: string;
	version_id: string;
	client_ip?: string;
	profile_id?: string;
	category: StreamingCategory;
	effective_bitrate_kbps: number;
	duration_secs: number;
	current_position_secs: number;
	started_at: string;
	last_heartbeat_at: string;
	master_playlist_url: string;
	active_transcode_job_id?: string | null;
	audio_streams?: AudioStreamSummary[];
	subtitle_streams?: SubtitleStreamSummary[];
	selected_audio_index?: number | null;
	selected_subtitle_index?: number | null;
	start_offset_secs?: number;
}

export interface HeartbeatRequest {
	position_secs: number;
	buffering: boolean;
}

export interface HeartbeatResponse {
	session_id: string;
	recorded_position_secs: number;
	session_active: boolean;
	message: string;
}

export interface QualityLevel {
	index: number;
	label: string;
	bitrate: number;
	width: number;
	height: number;
}

export interface TrackOption {
	id: number;
	label: string;
	language?: string | null;
	codec?: string;
	isDefault?: boolean;
}
