/**
 * Domain contracts and payload interfaces for Media Library and Watch History (`FR-MED-001`..`008`).
 */

export type MediaDomain = 'Movie' | 'Series' | 'Music' | 'Photo' | 'HomeVideo' | 'Book';

export interface CastMember {
	name: string;
	character: string;
	order: number;
	photo_path?: string | null;
}

export interface AudioStreamSummary {
	stream_index: number;
	codec: string;
	channels: string;
	language?: string | null;
	title?: string | null;
	bitrate_kbps?: number | null;
	sample_rate_hz?: number | null;
	is_default: boolean;
}

export interface SubtitleStreamSummary {
	stream_index: number;
	codec: string;
	language?: string | null;
	title?: string | null;
	is_default: boolean;
	is_forced: boolean;
	is_sdh: boolean;
	is_external: boolean;
	external_path?: string | null;
}

export interface MediaVersion {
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
	audio_streams: AudioStreamSummary[];
	subtitle_streams: SubtitleStreamSummary[];
	edition?: string | null;
}

export interface Movie {
	id: string;
	file_id: string;
	title: string;
	sort_title: string;
	original_title?: string | null;
	release_year?: number | null;
	duration_secs: number;
	overview?: string | null;
	tagline?: string | null;
	content_rating: string;
	genres: string[];
	studio?: string | null;
	directors: string[];
	writers: string[];
	cast: CastMember[];
	poster_path?: string | null;
	backdrop_path?: string | null;
	community_rating?: number | null;
	versions: MediaVersion[];
	created_at: string;
	updated_at: string;
}

export interface Episode {
	id: string;
	series_id: string;
	season_number: number;
	episode_number: number;
	absolute_number?: number | null;
	title: string;
	overview?: string | null;
	air_date?: string | null;
	duration_secs: number;
	thumbnail_path?: string | null;
	community_rating?: number | null;
	versions: MediaVersion[];
}

export interface Season {
	id: string;
	series_id: string;
	season_number: number;
	title?: string | null;
	overview?: string | null;
	poster_path?: string | null;
	episodes: Episode[];
}

export interface Series {
	id: string;
	title: string;
	sort_title: string;
	original_title?: string | null;
	first_aired_year?: number | null;
	overview?: string | null;
	status: string;
	content_rating: string;
	genres: string[];
	network?: string | null;
	poster_path?: string | null;
	backdrop_path?: string | null;
	community_rating?: number | null;
	seasons: Season[];
}

export interface Track {
	id: string;
	file_id: string;
	title: string;
	artist: string;
	album_artist?: string | null;
	album: string;
	track_number: number;
	disc_number: number;
	duration_secs: number;
	release_year?: number | null;
	genres: string[];
	cover_path?: string | null;
	bitrate_kbps?: number | null;
	sample_rate_hz?: number | null;
	channels: string;
}

export interface Photo {
	id: string;
	file_id: string;
	title: string;
	date_taken?: string | null;
	width: number;
	height: number;
	orientation?: number | null;
	camera_make?: string | null;
	camera_model?: string | null;
	lens_model?: string | null;
	iso?: number | null;
	exposure_time_sec?: number | null;
	f_number?: number | null;
	focal_length_mm?: number | null;
}

export type PlaybackState = 'Unplayed' | 'InProgress' | 'Completed';

export interface WatchProgress {
	media_id: string;
	profile_id: string;
	position_secs: number;
	duration_secs: number;
	state: PlaybackState;
	progress_ratio: number;
	play_count: number;
	last_played_at: string;
	device_id?: string | null;
	selected_audio_stream?: number | null;
	selected_subtitle_stream?: number | null;
	subtitle_enabled: boolean;
}

export interface QuarantineEntry {
	file_path: string;
	error_message: string;
	quarantined_at: string;
}

export type ScannerPhase = 'Idle' | 'Discovering' | 'Probing' | 'Completed' | 'Cancelled' | { Failed: string };

export interface ScannerProgress {
	phase: ScannerPhase | string;
	total_discovered: number;
	total_probed: number;
	total_skipped: number;
	total_quarantined: number;
	current_file?: string | null;
	quarantined: QuarantineEntry[];
}

export interface UnifiedSearchResponse {
	movies: Movie[];
	series: Series[];
	tracks: Track[];
	photos: Photo[];
	books?: unknown[];
}

export interface MovieQueryParams {
	genre?: string;
	max_age?: number;
	q?: string;
}

export interface TrackQueryParams {
	artist?: string;
}

export interface ScanRequest {
	path?: string;
	force_rescan?: boolean;
}

export interface ScanResponse {
	status: string;
	target_path?: string | null;
	force_rescan: boolean;
	message: string;
}

export interface UpdateProgressRequest {
	media_id: string;
	position_secs: number;
	duration_secs: number;
	selected_audio_stream?: number;
	selected_subtitle_stream?: number;
	subtitle_enabled?: boolean;
}

export interface MarkCompletedRequest {
	media_id: string;
	duration_secs: number;
}
