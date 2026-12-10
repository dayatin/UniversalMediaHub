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
	has_gps?: boolean;
	gps_latitude?: number | null;
	gps_longitude?: number | null;
	gps_altitude_m?: number | null;
}

export interface PhotoTimelineBucket {
	key: string;
	year: number;
	month: number;
	day: number;
	label: string;
	month_key: string;
	count: number;
	start_index: number;
}

export interface PhotoTimelineResponse {
	total: number;
	gps_count: number;
	buckets: PhotoTimelineBucket[];
	photos: Photo[];
}

export interface PhotoMapPin {
	id: string;
	title: string;
	date_taken?: string | null;
	lat: number;
	lon: number;
	altitude_m?: number | null;
	camera_make?: string | null;
	camera_model?: string | null;
	width: number;
	height: number;
}

export interface PhotoMapResponse {
	total_geotagged: number;
	pins: PhotoMapPin[];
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

export interface SearchFacetsSummary {
	genres: string[];
	years: number[];
	resolutions: string[];
	codecs: string[];
	tags: string[];
}

export interface UnifiedSearchParams {
	q?: string;
	domain?: string;
	genre?: string;
	year?: number;
	resolution?: string;
	tag?: string;
	codec?: string;
	limit?: number;
}

export interface MediaTagSummary {
	tag: string;
	count: number;
}

export interface UnifiedSearchResponse {
	movies: Movie[];
	series: Series[];
	tracks: Track[];
	photos: Photo[];
	books?: unknown[];
	facets?: SearchFacetsSummary;
	total?: number;
	elapsed_ms?: number;
	engine?: string;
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

export interface FavoriteEntry {
	media_id: string;
	added_at: string;
}

export interface FavoriteToggleResponse {
	media_id: string;
	is_favorite: boolean;
	added_at?: string;
	removed?: boolean;
}

export interface EnrichedListEntry {
	item_id: string;
	media_id: string;
	kind: string;
	title: string;
	subtitle: string;
	version_id?: string | null;
	duration_secs: number;
	position: number;
	available: boolean;
	added_at: string;
}

export interface MediaCollection {
	id: string;
	profile_id: string;
	name: string;
	description: string;
	poster_media_id?: string | null;
	is_shared: boolean;
	created_at: string;
	updated_at: string;
	items: EnrichedListEntry[];
	item_count: number;
	stale_count: number;
}

export interface MediaPlaylist {
	id: string;
	profile_id: string;
	name: string;
	description: string;
	media_domain: 'video' | 'music' | 'mixed' | string;
	created_at: string;
	updated_at: string;
	items: EnrichedListEntry[];
	item_count: number;
	stale_count: number;
}

export interface RecommendationCard {
	id: string;
	kind: 'movie' | 'series' | string;
	title: string;
	subtitle: string;
	genres: string[];
	community_rating?: number | null;
	poster_path?: string | null;
	play_media_id: string;
	play_version_id?: string | null;
	duration_secs: number;
	match_reason: string;
}

export interface RecommendationsResponse {
	seed_title?: string | null;
	top_genres: string[];
	reason: string;
	items: RecommendationCard[];
}

export interface PhotoAlbum {
	id: string;
	profile_id: string;
	name: string;
	description: string;
	cover_photo_id?: string | null;
	created_at: string;
	updated_at: string;
	photo_count: number;
	photos: Photo[];
}

export interface PhotoVersionRecord {
	file_path: string;
	version_timestamp_ms: number;
	size_bytes: number;
}

export interface PhotoVersionsResponse {
	photo_id: string;
	root_id: string;
	is_readonly: boolean;
	versioning_enabled: boolean;
	versions: PhotoVersionRecord[];
}

export interface PhotoEditResponse {
	saved_mode: 'copy' | 'version' | string;
	photo: Photo;
	versions: PhotoVersionRecord[];
}

export interface BatchDeletePhotosResponse {
	deleted_count: number;
	deleted_ids: string[];
}

export interface AiGovernorMetrics {
	active_playback_sessions: number;
	is_yielding_to_playback: boolean;
	total_preemptions: number;
	active_inference_tasks: number;
	memory_cap_mb: number;
	worker_threads_cap: number;
}

export interface AiIndexStats {
	indexed_photos: number;
	total_tags: number;
	total_faces: number;
	total_clusters: number;
	estimated_ram_bytes: number;
}

export interface AiStatusResponse {
	enabled: boolean;
	provider: string;
	model_directory?: string;
	onnx_models_detected: string[];
	zero_outbound_network: boolean;
	estimated_ai_ram_mb: number;
	governor: AiGovernorMetrics;
	worker: {
		is_indexing: boolean;
		queue_depth: number;
		processed_photos: number;
		skipped_photos: number;
		preempted_count: number;
		last_engine_mode: string;
		last_error?: string | null;
	};
	stats: AiIndexStats;
}

export interface AiSemanticHit {
	photo: Photo;
	score: number;
	semantic_score: number;
	tags: string[];
	matched_people: string[];
	engine_mode: string;
}

export interface AiSearchResponse {
	query: string;
	total: number;
	hits: AiSemanticHit[];
}

export interface AiPersonCluster {
	person_id: string;
	name?: string | null;
	representative_photo_id: string;
	representative_bbox_json: string;
	photo_count: number;
	face_count: number;
	photo_ids: string[];
	updated_at: string;
}

export interface AiPeopleResponse {
	enabled: boolean;
	total_people?: number;
	people: AiPersonCluster[];
}
