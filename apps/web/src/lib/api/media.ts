/**
 * Typed REST API client for Media Catalog and Watch History (`FR-MED-001`..`008`).
 */

import { api } from './client';
import type {
	Movie,
	Series,
	Track,
	Photo,
	PhotoMapResponse,
	PhotoTimelineResponse,
	Episode,
	WatchProgress,
	ScannerProgress,
	UnifiedSearchResponse,
	UnifiedSearchParams,
	MediaTagSummary,
	MovieQueryParams,
	TrackQueryParams,
	ScanRequest,
	ScanResponse,
	UpdateProgressRequest,
	MarkCompletedRequest,
	FavoriteEntry,
	FavoriteToggleResponse,
	MediaCollection,
	MediaPlaylist,
	RecommendationsResponse,
	PhotoAlbum,
	PhotoVersionsResponse,
	PhotoEditResponse,
	BatchDeletePhotosResponse,
	AiStatusResponse,
	AiSearchResponse,
	AiPeopleResponse,
	AiPersonCluster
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
	 * Constructs an authenticated URL for rendering a scanned original photo.
	 */
	getPhotoUrl(photoId: string): string {
		const base = api.getBaseUrl();
		const path = `/api/v1/media/photos/${encodeURIComponent(photoId)}/file`;
		const token = api.getAccessToken();
		return token ? `${base}${path}?token=${encodeURIComponent(token)}` : `${base}${path}`;
	}

	/**
	 * Constructs an authenticated URL for a WebP thumbnail pyramid (`320` or `1080` px).
	 */
	getPhotoThumbnailUrl(photoId: string, size: 320 | 1080 = 320): string {
		const base = api.getBaseUrl();
		const path = `/api/v1/media/photos/${encodeURIComponent(photoId)}/thumbnail`;
		const token = api.getAccessToken();
		const params = new URLSearchParams({ size: String(size) });
		if (token) params.set('token', token);
		return `${base}${path}?${params.toString()}`;
	}

	/**
	 * Fetches reverse-chronological grouped photo timeline & scrubber buckets.
	 */
	async getPhotoTimeline(): Promise<PhotoTimelineResponse> {
		return api.get<PhotoTimelineResponse>('/api/v1/media/photos/timeline');
	}

	/**
	 * Fetches ACL-filtered geotagged photo coordinates for interactive map rendering.
	 */
	async getPhotoMap(): Promise<PhotoMapResponse> {
		return api.get<PhotoMapResponse>('/api/v1/media/photos/map');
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
	 * Constructs an authenticated URL for cached poster or backdrop artwork (`data/artwork/`).
	 */
	getArtworkUrl(mediaId: string, kind: 'poster' | 'backdrop' = 'poster'): string {
		const base = api.getBaseUrl();
		const path = `/api/v1/media/items/${encodeURIComponent(mediaId)}/artwork/${kind}`;
		const token = api.getAccessToken();
		return token ? `${base}${path}?token=${encodeURIComponent(token)}` : `${base}${path}`;
	}

	/**
	 * Unified cross-domain keyword search across movies, series, tracks, and photos.
	 */
	async searchMedia(q: string): Promise<UnifiedSearchResponse> {
		return this.unifiedSearch({ q });
	}

	/**
	 * Full-text SQLite FTS5 & multi-facet search (`GET /api/v1/search`).
	 */
	async unifiedSearch(params: UnifiedSearchParams): Promise<UnifiedSearchResponse> {
		const sp = new URLSearchParams();
		if (params.q?.trim()) sp.set('q', params.q.trim());
		if (params.domain && params.domain !== 'all') sp.set('domain', params.domain);
		if (params.genre) sp.set('genre', params.genre);
		if (params.year !== undefined) sp.set('year', params.year.toString());
		if (params.resolution) sp.set('resolution', params.resolution);
		if (params.tag) sp.set('tag', params.tag);
		if (params.codec) sp.set('codec', params.codec);
		if (params.limit !== undefined) sp.set('limit', params.limit.toString());

		const qs = sp.toString();
		const endpoint = qs ? `/api/v1/search?${qs}` : '/api/v1/search';
		return api.get<UnifiedSearchResponse>(endpoint);
	}

	/**
	 * Lists all custom user tags, counts, and per-item tag mappings for the authenticated profile.
	 */
	async listTagsSnapshot(): Promise<{ tags: MediaTagSummary[]; item_tags: Record<string, string[]> }> {
		const res = await api.get<{ tags: MediaTagSummary[]; item_tags?: Record<string, string[]> }>(
			'/api/v1/media/tags'
		);
		return {
			tags: Array.isArray(res?.tags) ? res.tags : [],
			item_tags: res?.item_tags && typeof res.item_tags === 'object' ? res.item_tags : {}
		};
	}

	/**
	 * Lists all custom user tags and counts for the authenticated profile.
	 */
	async listTags(): Promise<MediaTagSummary[]> {
		const snap = await this.listTagsSnapshot();
		return snap.tags;
	}

	/**
	 * Lists custom user tags attached to a specific media item.
	 */
	async getItemTags(mediaId: string): Promise<string[]> {
		const res = await api.get<{ media_id: string; tags: string[] }>(
			`/api/v1/media/items/${encodeURIComponent(mediaId)}/tags`
		);
		return Array.isArray(res?.tags) ? res.tags : [];
	}

	/**
	 * Attaches a custom user tag to a media item.
	 */
	async addItemTag(mediaId: string, tag: string): Promise<string[]> {
		const res = await api.post<{ media_id: string; tags: string[] }>(
			`/api/v1/media/items/${encodeURIComponent(mediaId)}/tags`,
			{ tag }
		);
		return Array.isArray(res?.tags) ? res.tags : [];
	}

	/**
	 * Removes a custom user tag from a media item.
	 */
	async removeItemTag(mediaId: string, tag: string): Promise<string[]> {
		const res = await api.delete<{ media_id: string; tags: string[] }>(
			`/api/v1/media/items/${encodeURIComponent(mediaId)}/tags/${encodeURIComponent(tag)}`
		);
		return Array.isArray(res?.tags) ? res.tags : [];
	}

	/**
	 * Triggers opt-in metadata enrichment (`UMH_TMDB_API_KEY`) for a movie or series.
	 */
	async enrichItem(mediaId: string): Promise<{ media_id: string; enriched: boolean; offline_only: boolean; message?: string }> {
		return api.post(`/api/v1/media/items/${encodeURIComponent(mediaId)}/enrich`, {});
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

	/**
	 * Lists all favorited media entries for the authenticated profile.
	 */
	async listFavorites(): Promise<FavoriteEntry[]> {
		return api.get<FavoriteEntry[]>('/api/v1/media/favorites');
	}

	/**
	 * Adds a media item to the authenticated profile's favorites.
	 */
	async addFavorite(mediaId: string): Promise<FavoriteToggleResponse> {
		return api.post<FavoriteToggleResponse>(`/api/v1/media/favorites/${encodeURIComponent(mediaId)}`, {});
	}

	/**
	 * Removes a media item from the authenticated profile's favorites.
	 */
	async removeFavorite(mediaId: string): Promise<FavoriteToggleResponse> {
		return api.delete<FavoriteToggleResponse>(`/api/v1/media/favorites/${encodeURIComponent(mediaId)}`);
	}

	/**
	 * Lists all custom media collections owned by the active profile.
	 */
	async listCollections(): Promise<MediaCollection[]> {
		const res = await api.get<{ collections: MediaCollection[] }>('/api/v1/collections');
		return Array.isArray(res?.collections) ? res.collections : [];
	}

	/**
	 * Creates a profile-scoped media collection.
	 */
	async createCollection(name: string, description = ''): Promise<MediaCollection> {
		return api.post<MediaCollection>('/api/v1/collections', { name, description });
	}

	/**
	 * Deletes a collection owned by the active profile.
	 */
	async deleteCollection(collectionId: string): Promise<{ deleted: boolean; id: string }> {
		return api.delete(`/api/v1/collections/${encodeURIComponent(collectionId)}`);
	}

	/**
	 * Adds a media item to a collection.
	 */
	async addToCollection(collectionId: string, mediaId: string, mediaKind = 'movie'): Promise<MediaCollection> {
		return api.post<MediaCollection>(
			`/api/v1/collections/${encodeURIComponent(collectionId)}/items`,
			{ media_id: mediaId, media_kind: mediaKind }
		);
	}

	/**
	 * Removes a media item from a collection.
	 */
	async removeFromCollection(collectionId: string, mediaId: string): Promise<MediaCollection> {
		return api.delete<MediaCollection>(
			`/api/v1/collections/${encodeURIComponent(collectionId)}/items/${encodeURIComponent(mediaId)}`
		);
	}

	/**
	 * Reorders media items within a collection.
	 */
	async reorderCollection(collectionId: string, mediaIds: string[]): Promise<MediaCollection> {
		return api.put<MediaCollection>(
			`/api/v1/collections/${encodeURIComponent(collectionId)}/reorder`,
			{ media_ids: mediaIds }
		);
	}

	/**
	 * Lists all custom ordered playlists owned by the active profile.
	 */
	async listPlaylists(): Promise<MediaPlaylist[]> {
		const res = await api.get<{ playlists: MediaPlaylist[] }>('/api/v1/playlists');
		return Array.isArray(res?.playlists) ? res.playlists : [];
	}

	/**
	 * Creates a custom ordered playlist (`video`, `music`, or `mixed`).
	 */
	async createPlaylist(
		name: string,
		description = '',
		mediaDomain: 'video' | 'music' | 'mixed' = 'mixed'
	): Promise<MediaPlaylist> {
		return api.post<MediaPlaylist>('/api/v1/playlists', {
			name,
			description,
			media_domain: mediaDomain
		});
	}

	/**
	 * Deletes a playlist owned by the active profile.
	 */
	async deletePlaylist(playlistId: string): Promise<{ deleted: boolean; id: string }> {
		return api.delete(`/api/v1/playlists/${encodeURIComponent(playlistId)}`);
	}

	/**
	 * Appends a media item to an ordered playlist.
	 */
	async addToPlaylist(playlistId: string, mediaId: string, mediaKind = 'movie'): Promise<MediaPlaylist> {
		return api.post<MediaPlaylist>(
			`/api/v1/playlists/${encodeURIComponent(playlistId)}/items`,
			{ media_id: mediaId, media_kind: mediaKind }
		);
	}

	/**
	 * Removes an entry from a playlist.
	 */
	async removeFromPlaylist(playlistId: string, itemId: string): Promise<MediaPlaylist> {
		return api.delete<MediaPlaylist>(
			`/api/v1/playlists/${encodeURIComponent(playlistId)}/items/${encodeURIComponent(itemId)}`
		);
	}

	/**
	 * Reorders playlist items by entry IDs.
	 */
	async reorderPlaylist(playlistId: string, itemIds: string[]): Promise<MediaPlaylist> {
		return api.put<MediaPlaylist>(
			`/api/v1/playlists/${encodeURIComponent(playlistId)}/reorder`,
			{ item_ids: itemIds }
		);
	}

	/**
	 * Prunes unavailable/deleted stale entries from a playlist.
	 */
	async cleanupPlaylist(playlistId: string): Promise<{ playlist_id: string; removed_count: number; playlist: MediaPlaylist }> {
		return api.post(`/api/v1/playlists/${encodeURIComponent(playlistId)}/cleanup`, {});
	}

	/**
	 * Fetches personalized "Because you watched..." recommendations for the active profile.
	 */
	async getRecommendations(limit = 16): Promise<RecommendationsResponse> {
		return api.get<RecommendationsResponse>(`/api/v1/media/recommendations?limit=${limit}`);
	}

	/**
	 * Lists all profile-owned photo albums (`Subphase 4.1.2`).
	 */
	async listPhotoAlbums(): Promise<PhotoAlbum[]> {
		const res = await api.get<{ albums: PhotoAlbum[] }>('/api/v1/photos/albums');
		return res.albums ?? [];
	}

	/**
	 * Creates a photo album with optional initial photo IDs.
	 */
	async createPhotoAlbum(name: string, description = '', photoIds: string[] = []): Promise<PhotoAlbum> {
		return api.post<PhotoAlbum>('/api/v1/photos/albums', {
			name,
			description,
			photo_ids: photoIds
		});
	}

	/**
	 * Updates album title, description, or cover photo.
	 */
	async updatePhotoAlbum(
		albumId: string,
		payload: { name?: string; description?: string; cover_photo_id?: string }
	): Promise<PhotoAlbum> {
		return api.put<PhotoAlbum>(`/api/v1/photos/albums/${encodeURIComponent(albumId)}`, payload);
	}

	/**
	 * Deletes a photo album (original photos remain untouched on disk).
	 */
	async deletePhotoAlbum(albumId: string): Promise<{ deleted: boolean; id: string }> {
		return api.delete(`/api/v1/photos/albums/${encodeURIComponent(albumId)}`);
	}

	/**
	 * Batch-adds selected photos into an album.
	 */
	async addPhotosToAlbum(albumId: string, photoIds: string[]): Promise<PhotoAlbum> {
		return api.post<PhotoAlbum>(`/api/v1/photos/albums/${encodeURIComponent(albumId)}/items`, {
			photo_ids: photoIds
		});
	}

	/**
	 * Removes a photo reference from an album.
	 */
	async removePhotoFromAlbum(albumId: string, photoId: string): Promise<PhotoAlbum> {
		return api.delete<PhotoAlbum>(
			`/api/v1/photos/albums/${encodeURIComponent(albumId)}/items/${encodeURIComponent(photoId)}`
		);
	}

	/**
	 * Streams a ZIP archive containing multiple selected photos (`POST /api/v1/photos/batch/download`).
	 */
	async downloadPhotosZip(photoIds: string[], archiveName = 'umh-photos-export'): Promise<Blob> {
		const token = api.getAccessToken();
		const headers: HeadersInit = { 'Content-Type': 'application/json' };
		if (token) headers['Authorization'] = `Bearer ${token}`;
		const res = await fetch(`${api.getBaseUrl()}/api/v1/photos/batch/download`, {
			method: 'POST',
			headers,
			body: JSON.stringify({ photo_ids: photoIds, archive_name: archiveName })
		});
		if (!res.ok) {
			const msg = await res.text().catch(() => `HTTP ${res.status}`);
			throw new Error(msg || `ZIP export failed (${res.status})`);
		}
		return res.blob();
	}

	/**
	 * Applies a custom tag across multiple selected photos.
	 */
	async batchTagPhotos(photoIds: string[], tag: string): Promise<{ tagged_count: number; tag: string }> {
		return api.post('/api/v1/photos/batch/tag', { photo_ids: photoIds, tag });
	}

	/**
	 * Deletes selected photos on writable roots (`ReadOnly` roots rejected cleanly with `403`).
	 */
	async batchDeletePhotos(photoIds: string[]): Promise<BatchDeletePhotosResponse> {
		return api.post<BatchDeletePhotosResponse>('/api/v1/photos/batch/delete', {
			photo_ids: photoIds
		});
	}

	/**
	 * Fetches VFS `.umh-versions` snapshots and ReadOnly status for a photo.
	 */
	async getPhotoVersions(photoId: string): Promise<PhotoVersionsResponse> {
		return api.get<PhotoVersionsResponse>(`/api/v1/photos/${encodeURIComponent(photoId)}/versions`);
	}

	/**
	 * Restores an archived original photo revision via VFS versioning.
	 */
	async restorePhotoVersion(
		photoId: string,
		versionTimestampMs: number
	): Promise<{ status: string; photo?: Photo | null; size_bytes: number }> {
		return api.post(`/api/v1/photos/${encodeURIComponent(photoId)}/versions/restore`, {
			version_timestamp_ms: versionTimestampMs
		});
	}

	/**
	 * Commits a non-destructive photo edit either as a sibling copy or as a VFS-versioned revision.
	 */
	async savePhotoEdit(
		photoId: string,
		fileBlob: Blob,
		mode: 'copy' | 'version' = 'copy',
		format: 'jpg' | 'png' | 'webp' = 'jpg'
	): Promise<PhotoEditResponse> {
		const form = new FormData();
		form.append('mode', mode);
		form.append('format', format);
		form.append('file', fileBlob, `edited.${format}`);
		return api.request<PhotoEditResponse>(
			`/api/v1/photos/${encodeURIComponent(photoId)}/edit`,
			{
				method: 'POST',
				body: form
			}
		);
	}

	/**
	 * Fetches local AI activation status, ONNX model availability, and governor metrics (`Subphase 4.2.1`).
	 */
	async getAiStatus(): Promise<AiStatusResponse> {
		return api.get<AiStatusResponse>('/api/v1/ai/status');
	}

	/**
	 * Triggers local offline photo indexing (`POST /api/v1/ai/index`).
	 */
	async triggerAiIndex(force = false, sync = false): Promise<{ status: string; queued_count: number }> {
		return api.post('/api/v1/ai/index', { force, sync });
	}

	/**
	 * Runs hybrid semantic vector + object tag + named person search (`GET /api/v1/ai/search`).
	 */
	async aiSemanticSearch(q: string, limit = 25): Promise<AiSearchResponse> {
		const params = new URLSearchParams({ q, limit: String(limit) });
		return api.get<AiSearchResponse>(`/api/v1/ai/search?${params.toString()}`);
	}

	/**
	 * Lists ACL-filtered face clusters (`GET /api/v1/photos/people`).
	 */
	async listPeopleClusters(): Promise<AiPeopleResponse> {
		return api.get<AiPeopleResponse>('/api/v1/photos/people');
	}

	/**
	 * Loads photos depicted inside a specific person cluster (`GET /api/v1/photos/people/{id}`).
	 */
	async getPersonPhotos(personId: string): Promise<{ person: AiPersonCluster; photos: Photo[] }> {
		return api.get(`/api/v1/photos/people/${encodeURIComponent(personId)}`);
	}

	/**
	 * Names or renames a face cluster (`PUT /api/v1/photos/people/{id}`).
	 */
	async renamePersonCluster(personId: string, name: string): Promise<{ person_id: string; name: string }> {
		return api.put(`/api/v1/photos/people/${encodeURIComponent(personId)}`, { name });
	}

	/**
	 * Merges `sourcePersonId` into `targetPersonId` (`POST /api/v1/photos/people/merge`).
	 */
	async mergePeopleClusters(
		sourcePersonId: string,
		targetPersonId: string
	): Promise<{ merged: boolean }> {
		return api.post('/api/v1/photos/people/merge', {
			source_person_id: sourcePersonId,
			target_person_id: targetPersonId
		});
	}
}

export const mediaApi = new MediaApi();
