/**
 * Typed REST API client for Media Catalog and Watch History (`FR-MED-001`..`008`).
 */

import { api } from './client';
import type {
	Movie,
	Series,
	Track,
	Photo,
	Episode,
	WatchProgress,
	ScannerProgress,
	UnifiedSearchResponse,
	MovieQueryParams,
	TrackQueryParams,
	ScanRequest,
	ScanResponse,
	UpdateProgressRequest,
	MarkCompletedRequest
} from '../types/media';

export class MediaApi {
	/**
	 * Lists all indexed movies, with optional genre, age rating, and title query filters.
	 */
	async listMovies(params?: MovieQueryParams): Promise<Movie[]> {
		const searchParams = new URLSearchParams();
		if (params?.genre) searchParams.set('genre', params.genre);
		if (params?.max_age !== undefined) searchParams.set('max_age', params.max_age.toString());
		if (params?.q) searchParams.set('q', params.q);

		const qs = searchParams.toString();
		const endpoint = qs ? `/api/v1/media/movies?${qs}` : '/api/v1/media/movies';
		return api.get<Movie[]>(endpoint);
	}

	/**
	 * Retrieves detailed metadata for a single movie.
	 */
	async getMovie(id: string): Promise<Movie> {
		return api.get<Movie>(`/api/v1/media/movies/${encodeURIComponent(id)}`);
	}

	/**
	 * Lists all indexed episodic television series.
	 */
	async listSeries(): Promise<Series[]> {
		return api.get<Series[]>('/api/v1/media/series');
	}

	/**
	 * Retrieves detailed metadata for a series including seasons and episodes.
	 */
	async getSeries(id: string): Promise<Series> {
		return api.get<Series>(`/api/v1/media/series/${encodeURIComponent(id)}`);
	}

	/**
	 * Lists music audio tracks, with optional artist filter.
	 */
	async listTracks(params?: TrackQueryParams): Promise<Track[]> {
		const searchParams = new URLSearchParams();
		if (params?.artist) searchParams.set('artist', params.artist);

		const qs = searchParams.toString();
		const endpoint = qs ? `/api/v1/media/tracks?${qs}` : '/api/v1/media/tracks';
		return api.get<Track[]>(endpoint);
	}

	/**
	 * Lists personal photographs.
	 */
	async listPhotos(): Promise<Photo[]> {
		return api.get<Photo[]>('/api/v1/media/photos');
	}

	/**
	 * Constructs an authenticated URL for rendering a scanned photo preview.
	 */
	getPhotoUrl(photoId: string): string {
		const base = api.getBaseUrl();
		const path = `/api/v1/media/photos/${encodeURIComponent(photoId)}/file`;
		const token = api.getAccessToken();
		return token ? `${base}${path}?token=${encodeURIComponent(token)}` : `${base}${path}`;
	}

	/**
	 * Constructs an authenticated URL for an FFmpeg-extracted or cached JPEG thumbnail.
	 */
	getThumbnailUrl(mediaId: string): string {
		const base = api.getBaseUrl();
		const path = `/api/v1/media/items/${encodeURIComponent(mediaId)}/thumbnail`;
		const token = api.getAccessToken();
		return token ? `${base}${path}?token=${encodeURIComponent(token)}` : `${base}${path}`;
	}

	/**
	 * Unified cross-domain keyword search across movies, series, tracks, and photos.
	 */
	async searchMedia(q: string): Promise<UnifiedSearchResponse> {
		return api.get<UnifiedSearchResponse>(`/api/v1/media/search?q=${encodeURIComponent(q)}`);
	}

	/**
	 * Triggers a 2-phase bounded media library indexing scan (`FR-MED-001`, `FR-MED-005`).
	 */
	async triggerScan(payload?: ScanRequest): Promise<ScanResponse> {
		return api.post<ScanResponse>('/api/v1/media/scan', payload ?? {});
	}

	/**
	 * Retrieves real-time scanner progress and telemetry.
	 */
	async getScanStatus(): Promise<ScannerProgress> {
		return api.get<ScannerProgress>('/api/v1/media/scan/status');
	}

	/**
	 * Reports playback progress (10s heartbeats) updating watch history (`FR-MED-007`).
	 */
	async updateWatchProgress(payload: UpdateProgressRequest): Promise<WatchProgress> {
		return api.post<WatchProgress>('/api/v1/media/watch-history/progress', payload);
	}

	/**
	 * Retrieves watch progress for a single media item.
	 */
	async getWatchProgress(mediaId: string): Promise<WatchProgress> {
		return api.get<WatchProgress>(`/api/v1/media/watch-history/progress/${encodeURIComponent(mediaId)}`);
	}

	/**
	 * Explicitly marks a media item as completed.
	 */
	async markCompleted(payload: MarkCompletedRequest): Promise<WatchProgress> {
		return api.post<WatchProgress>('/api/v1/media/watch-history/completed', payload);
	}

	/**
	 * Resets playback progress for a media item to unplayed.
	 */
	async markUnplayed(mediaId: string): Promise<{ reset: boolean; media_id: string }> {
		return api.delete<{ reset: boolean; media_id: string }>(
			`/api/v1/media/watch-history/unplayed/${encodeURIComponent(mediaId)}`
		);
	}

	/**
	 * Retrieves all watch history entries for the authenticated profile.
	 */
	async getWatchHistory(): Promise<WatchProgress[]> {
		return api.get<WatchProgress[]>('/api/v1/media/watch-history');
	}

	/**
	 * Retrieves in-progress media items for the "Continue Watching" carousel (`FR-MED-007`).
	 */
	async getContinueWatching(limit = 20): Promise<WatchProgress[]> {
		return api.get<WatchProgress[]>(`/api/v1/media/continue-watching?limit=${limit}`);
	}

	/**
	 * Retrieves next-up episodic recommendations for in-progress series (`FR-MED-008`).
	 */
	async getNextUp(): Promise<Episode[]> {
		const raw = await api.get<Array<Episode | { episode?: Episode }>>('/api/v1/media/next-up');
		if (!Array.isArray(raw)) return [];
		return raw
			.map((item) => ('episode' in item && item.episode ? item.episode : (item as Episode)))
			.filter((ep): ep is Episode => Boolean(ep && ep.id));
	}
}

export const mediaApi = new MediaApi();
