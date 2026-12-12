import { describe, it, expect, vi, beforeEach } from 'vitest';
import { mediaStore } from '../src/lib/stores/media.svelte';
import { mediaApi } from '../src/lib/api/media';
import { wsClient } from '../src/lib/api/ws';
import { playerStore } from '../src/lib/stores/player.svelte';
import { api } from '../src/lib/api/client';
import type { Movie, Series, MediaVersion, WatchProgress, ScannerProgress } from '../src/lib/types/media';

const mockMovie: Movie = {
	id: 'mov-1',
	file_id: 'file-1',
	title: 'Interstellar Odyssey',
	sort_title: 'Interstellar Odyssey',
	release_year: 2024,
	duration_secs: 7200,
	overview: 'A deep space mission beyond the known universe.',
	tagline: 'Mankind was born on Earth. It was never meant to die here.',
	content_rating: 'PG-13',
	genres: ['Sci-Fi', 'Adventure'],
	directors: ['Christopher Nolan'],
	writers: ['Jonathan Nolan'],
	cast: [{ name: 'Matthew McConaughey', character: 'Cooper', order: 0 }],
	poster_path: '/posters/interstellar.jpg',
	backdrop_path: '/backdrops/interstellar.jpg',
	community_rating: 8.9,
	versions: [
		{
			version_id: 'v-4k',
			file_id: 'file-1',
			host_id: 'host-1',
			resolution: 'Uhd4k',
			width: 3840,
			height: 2160,
			video_codec: 'hevc',
			bitrate_kbps: 22000,
			hdr: 'Hdr10',
			frame_rate: 24.0,
			audio_streams: [],
			subtitle_streams: []
		}
	],
	created_at: '2026-11-29T12:00:00Z',
	updated_at: '2026-11-29T12:00:00Z'
};

const mockSeries: Series = {
	id: 'ser-1',
	title: 'Cyberpunk Chronicles',
	sort_title: 'Cyberpunk Chronicles',
	first_aired_year: 2025,
	overview: 'Neon city intrigue and high-stakes hacking.',
	status: 'Continuing',
	content_rating: 'TV-MA',
	genres: ['Sci-Fi', 'Action'],
	network: 'Universal Stream',
	poster_path: '/posters/cyberpunk.jpg',
	seasons: [
		{
			id: 'sea-1',
			series_id: 'ser-1',
			season_number: 1,
			title: 'Season 1',
			episodes: [
				{
					id: 'ep-1',
					series_id: 'ser-1',
					season_number: 1,
					episode_number: 1,
					title: 'Ghost in the Net',
					duration_secs: 3300,
					versions: []
				}
			]
		}
	]
};

describe('Media Store & Utilities (Subphase 2.2.6)', () => {
	beforeEach(() => {
		mediaStore.movies = [];
		mediaStore.series = [];
		mediaStore.tracks = [];
		mediaStore.photos = [];
		mediaStore.continueWatching = [];
		mediaStore.nextUp = [];
		mediaStore.favorites = [];
		mediaStore.watchHistory = [];
		mediaStore.searchQuery = '';
		mediaStore.selectedGenre = '';
		mediaStore.activeDomain = 'movies';
	});

	it('formats duration seconds into human-readable strings', () => {
		expect(mediaStore.formatDuration(0)).toBe('0m');
		expect(mediaStore.formatDuration(45)).toBe('45s');
		expect(mediaStore.formatDuration(125)).toBe('2m 5s');
		expect(mediaStore.formatDuration(180)).toBe('3m');
		expect(mediaStore.formatDuration(3600)).toBe('1h');
		expect(mediaStore.formatDuration(5400)).toBe('1h 30m');
		expect(mediaStore.formatDuration(7325)).toBe('2h 2m');
	});

	it('resolves highest resolution and HDR badge label from available versions', () => {
		const versions4k: MediaVersion[] = [
			{
				version_id: 'v1',
				file_id: 'f1',
				host_id: 'h1',
				resolution: '4K',
				width: 3840,
				height: 2160,
				video_codec: 'hevc',
				bitrate_kbps: 20000,
				hdr: 'DolbyVision',
				frame_rate: 23.976,
				audio_streams: [],
				subtitle_streams: []
			}
		];
		expect(mediaStore.getResolutionBadge(versions4k)).toBe('4K DolbyVision');

		const versions1080p: MediaVersion[] = [
			{
				version_id: 'v2',
				file_id: 'f2',
				host_id: 'h1',
				resolution: '1080p',
				width: 1920,
				height: 1080,
				video_codec: 'h264',
				bitrate_kbps: 8000,
				hdr: 'Sdr',
				frame_rate: 24.0,
				audio_streams: [],
				subtitle_streams: []
			}
		];
		expect(mediaStore.getResolutionBadge(versions1080p)).toBe('1080p');

		expect(mediaStore.getResolutionBadge([])).toBe('');
	});

	it('filters movies accurately by genre and search query', () => {
		const movie2: Movie = {
			...mockMovie,
			id: 'mov-2',
			title: 'Blade Runner 2099',
			sort_title: 'Blade Runner 2099',
			genres: ['Sci-Fi', 'Noir']
		};
		const movie3: Movie = {
			...mockMovie,
			id: 'mov-3',
			title: 'The Grand Budapest Hotel',
			sort_title: 'Grand Budapest Hotel',
			genres: ['Comedy', 'Drama']
		};

		mediaStore.movies = [mockMovie, movie2, movie3];

		// Filter by genre
		mediaStore.selectedGenre = 'Comedy';
		expect(mediaStore.filteredMovies.length).toBe(1);
		expect(mediaStore.filteredMovies[0].id).toBe('mov-3');

		// Reset genre, filter by query
		mediaStore.selectedGenre = '';
		mediaStore.searchQuery = 'blade';
		expect(mediaStore.filteredMovies.length).toBe(1);
		expect(mediaStore.filteredMovies[0].id).toBe('mov-2');

		// Combine genre and query
		mediaStore.selectedGenre = 'Sci-Fi';
		mediaStore.searchQuery = 'interstellar';
		expect(mediaStore.filteredMovies.length).toBe(1);
		expect(mediaStore.filteredMovies[0].id).toBe('mov-1');
	});

	it('aggregates unique genres across all movies and series', () => {
		mediaStore.movies = [mockMovie];
		mediaStore.series = [mockSeries];

		// MockMovie has ['Sci-Fi', 'Adventure'], mockSeries has ['Sci-Fi', 'Action']
		const genres = mediaStore.allGenres;
		expect(genres).toContain('Action');
		expect(genres).toContain('Adventure');
		expect(genres).toContain('Sci-Fi');
		expect(genres.filter((g) => g === 'Sci-Fi').length).toBe(1);
	});

	it('identifies featured hero spotlight item', () => {
		expect(mediaStore.featuredItem).toBeNull();
		mediaStore.movies = [mockMovie];
		expect(mediaStore.featuredItem?.id).toBe('mov-1');
	});
});

describe('Media REST API Client (Subphase 2.2.6)', () => {
	it('calls GET /api/v1/media/movies with query params', async () => {
		const spy = vi.spyOn(api, 'get').mockResolvedValue([mockMovie]);

		const res = await mediaApi.listMovies({ genre: 'Sci-Fi', max_age: 13, q: 'odyssey' });
		expect(spy).toHaveBeenCalledWith('/api/v1/media/movies?genre=Sci-Fi&max_age=13&q=odyssey');
		expect(res).toEqual([mockMovie]);
		spy.mockRestore();
	});

	it('calls GET /api/v1/media/movies/:id and GET /api/v1/media/series/:id', async () => {
		const spy = vi.spyOn(api, 'get').mockResolvedValue(mockMovie);

		await mediaApi.getMovie('mov-1');
		expect(spy).toHaveBeenCalledWith('/api/v1/media/movies/mov-1');

		spy.mockResolvedValue(mockSeries);
		await mediaApi.getSeries('ser-1');
		expect(spy).toHaveBeenCalledWith('/api/v1/media/series/ser-1');

		spy.mockRestore();
	});

	it('calls POST /api/v1/media/scan and GET /api/v1/media/scan/status', async () => {
		const postSpy = vi.spyOn(api, 'post').mockResolvedValue({
			status: 'scan_initiated',
			force_rescan: true,
			message: 'Scan started'
		});
		const getSpy = vi.spyOn(api, 'get').mockResolvedValue({
			phase: 'Discovering',
			total_discovered: 42,
			total_probed: 0,
			total_skipped: 10,
			total_quarantined: 0,
			quarantined: []
		} as ScannerProgress);

		const scanRes = await mediaApi.triggerScan({ path: '/media/movies', force_rescan: true });
		expect(postSpy).toHaveBeenCalledWith('/api/v1/media/scan', {
			path: '/media/movies',
			force_rescan: true
		});
		expect(scanRes.status).toBe('scan_initiated');

		const statusRes = await mediaApi.getScanStatus();
		expect(getSpy).toHaveBeenCalledWith('/api/v1/media/scan/status');
		expect(statusRes.total_discovered).toBe(42);

		postSpy.mockRestore();
		getSpy.mockRestore();
	});

	it('calls watch history progress and continue watching endpoints', async () => {
		const postSpy = vi.spyOn(api, 'post').mockResolvedValue({
			media_id: 'mov-1',
			profile_id: 'prof-1',
			position_secs: 1200,
			duration_secs: 7200,
			state: 'InProgress',
			progress_ratio: 0.166,
			play_count: 0,
			last_played_at: '2026-11-29T12:00:00Z',
			subtitle_enabled: false
		} as WatchProgress);

		const getSpy = vi.spyOn(api, 'get').mockResolvedValue([
			{
				media_id: 'mov-1',
				profile_id: 'prof-1',
				position_secs: 1200,
				duration_secs: 7200,
				state: 'InProgress',
				progress_ratio: 0.166,
				play_count: 0,
				last_played_at: '2026-11-29T12:00:00Z',
				subtitle_enabled: false
			}
		]);

		const delSpy = vi.spyOn(api, 'delete').mockResolvedValue({
			reset: true,
			media_id: 'mov-1'
		});

		await mediaApi.updateWatchProgress({ media_id: 'mov-1', position_secs: 1200, duration_secs: 7200 });
		expect(postSpy).toHaveBeenCalledWith('/api/v1/media/watch-history/progress', {
			media_id: 'mov-1',
			position_secs: 1200,
			duration_secs: 7200
		});

		const continueList = await mediaApi.getContinueWatching(10);
		expect(getSpy).toHaveBeenCalledWith('/api/v1/media/continue-watching?limit=10');
		expect(continueList.length).toBe(1);

		const unplayedRes = await mediaApi.markUnplayed('mov-1');
		expect(delSpy).toHaveBeenCalledWith('/api/v1/media/watch-history/unplayed/mov-1');
		expect(unplayedRes.reset).toBe(true);

		postSpy.mockRestore();
		getSpy.mockRestore();
		delSpy.mockRestore();
	});

	it('calls next-up episodic recommendations endpoint', async () => {
		const getSpy = vi.spyOn(api, 'get').mockResolvedValue([
			{
				id: 'ep-2',
				series_id: 'ser-1',
				season_number: 1,
				episode_number: 2,
				title: 'Neural Drift',
				duration_secs: 3100,
				versions: []
			}
		]);

		const nextUp = await mediaApi.getNextUp();
		expect(getSpy).toHaveBeenCalledWith('/api/v1/media/next-up');
		expect(nextUp.length).toBe(1);
		expect(nextUp[0].title).toBe('Neural Drift');

		getSpy.mockRestore();
	});

	it('marks media played/unplayed, updates watch history state, and constructs photo preview URLs', async () => {
		const completedRecord: WatchProgress = {
			media_id: 'mov-1',
			profile_id: 'prof-1',
			position_secs: 7200,
			duration_secs: 7200,
			state: 'Completed',
			progress_ratio: 1.0,
			play_count: 1,
			last_played_at: '2026-12-06T16:00:00Z',
			subtitle_enabled: false
		};

		vi.spyOn(mediaApi, 'markCompleted').mockResolvedValue(completedRecord);
		vi.spyOn(mediaApi, 'markUnplayed').mockResolvedValue({ reset: true, media_id: 'mov-1' });
		vi.spyOn(mediaApi, 'getContinueWatching').mockResolvedValue([]);
		vi.spyOn(mediaApi, 'getNextUp').mockResolvedValue([]);
		const historySpy = vi
			.spyOn(mediaApi, 'getWatchHistory')
			.mockResolvedValueOnce([completedRecord])
			.mockResolvedValueOnce([]);

		await mediaStore.markPlayed('mov-1', 7200);
		expect(mediaStore.isCompleted('mov-1')).toBe(true);
		expect(mediaStore.getProgressRatio('mov-1')).toBe(1.0);

		await mediaStore.markUnplayed('mov-1');
		expect(mediaStore.isCompleted('mov-1')).toBe(false);
		expect(historySpy).toHaveBeenCalledTimes(2);

		vi.spyOn(api, 'getBaseUrl').mockReturnValue('http://127.0.0.1:8080');
		vi.spyOn(api, 'getAccessToken').mockReturnValue('tok123');
		expect(mediaApi.getPhotoUrl('photo-abc')).toBe(
			'http://127.0.0.1:8080/api/v1/media/photos/photo-abc/file?token=tok123'
		);
		expect(mediaApi.getThumbnailUrl('ep-1')).toBe(
			'http://127.0.0.1:8080/api/v1/media/items/ep-1/thumbnail?token=tok123'
		);
	});

	it('flattens and filters episodes across series and seasons for direct dashboard access', () => {
		mediaStore.series = [mockSeries];
		expect(mediaStore.filteredEpisodes.length).toBe(1);
		expect(mediaStore.filteredEpisodes[0].episode.title).toBe('Ghost in the Net');

		mediaStore.searchQuery = 's1e1';
		expect(mediaStore.filteredEpisodes.length).toBe(1);

		mediaStore.searchQuery = 'nonexistent';
		expect(mediaStore.filteredEpisodes.length).toBe(0);
	});

	it('resolves spotlightHero for movies and falls back cleanly to TV series', () => {
		mediaStore.movies = [];
		mediaStore.series = [];
		mediaStore.searchQuery = '';
		mediaStore.selectedGenre = '';
		expect(mediaStore.spotlightHero).toBeNull();

		mediaStore.series = [mockSeries];
		expect(mediaStore.spotlightHero?.kind).toBe('series');
		expect(mediaStore.spotlightHero?.id).toBe('ser-1');
		expect(mediaStore.spotlightHero?.playMediaId).toBe('ep-1');

		mediaStore.movies = [mockMovie];
		expect(mediaStore.spotlightHero?.kind).toBe('movie');
		expect(mediaStore.spotlightHero?.id).toBe('mov-1');
	});

	it('aggregates recentlyAdded across movies and series and resolves favorites via API', async () => {
		mediaStore.movies = [mockMovie];
		mediaStore.series = [mockSeries];
		mediaStore.searchQuery = '';
		mediaStore.selectedGenre = '';
		mediaStore.favorites = [];
		expect(mediaStore.recentlyAdded.map((r) => r.id)).toEqual(['mov-1', 'ser-1']);

		const addSpy = vi.spyOn(mediaApi, 'addFavorite').mockResolvedValue({
			media_id: 'ser-1',
			is_favorite: true,
			added_at: '2026-12-09T12:00:00Z'
		});
		const delSpy = vi.spyOn(mediaApi, 'removeFavorite').mockResolvedValue({
			media_id: 'ser-1',
			is_favorite: false,
			removed: true
		});

		const added = await mediaStore.toggleFavorite('ser-1');
		expect(added).toBe(true);
		expect(addSpy).toHaveBeenCalledWith('ser-1');
		expect(mediaStore.isFavorite('ser-1')).toBe(true);
		expect(mediaStore.favoriteItems.map((f) => f.id)).toEqual(['ser-1']);

		const removed = await mediaStore.toggleFavorite('ser-1');
		expect(removed).toBe(false);
		expect(delSpy).toHaveBeenCalledWith('ser-1');
		expect(mediaStore.isFavorite('ser-1')).toBe(false);
		expect(mediaStore.favoriteItems.length).toBe(0);

		addSpy.mockRestore();
		delSpy.mockRestore();
	});

	it('executes SQLite FTS5 unifiedSearch URL params, multi-facet filtering, tags CRUD, and local artwork URLs', async () => {
		const getSpy = vi.spyOn(api, 'get').mockResolvedValue({
			movies: [mockMovie],
			series: [],
			tracks: [],
			photos: [],
			elapsed_ms: 4.2,
			engine: 'sqlite_fts5'
		});
		vi.spyOn(api, 'getBaseUrl').mockReturnValue('http://127.0.0.1:8080');
		vi.spyOn(api, 'getAccessToken').mockReturnValue('tok321');

		mediaStore.clearFilters();
		mediaStore.movies = [mockMovie];
		mediaStore.series = [mockSeries];

		const res = await mediaApi.unifiedSearch({
			q: 'Matrix',
			domain: 'movies',
			genre: 'Sci-Fi',
			year: 1999,
			resolution: '1080p',
			tag: 'cyberpunk',
			codec: 'h264'
		});
		expect(getSpy).toHaveBeenCalledWith(
			'/api/v1/search?q=Matrix&domain=movies&genre=Sci-Fi&year=1999&resolution=1080p&tag=cyberpunk&codec=h264'
		);
		expect(res.engine).toBe('sqlite_fts5');

		expect(mediaApi.getArtworkUrl('mov-1', 'poster')).toBe(
			'http://127.0.0.1:8080/api/v1/media/items/mov-1/artwork/poster?token=tok321'
		);
		expect(mediaStore.resolvePosterUrl('movie', 'mov-1', 'C:\\media\\poster.jpg')).toBe(
			'http://127.0.0.1:8080/api/v1/media/items/mov-1/artwork/poster?token=tok321'
		);
		expect(mediaStore.resolveBackdropUrl('movie', 'mov-1', 'C:\\media\\fanart.jpg', null)).toBe(
			'http://127.0.0.1:8080/api/v1/media/items/mov-1/artwork/backdrop?token=tok321'
		);

		const addTagSpy = vi.spyOn(mediaApi, 'addItemTag').mockResolvedValue(['cyberpunk']);
		const listTagSpy = vi
			.spyOn(mediaApi, 'listTagsSnapshot')
			.mockResolvedValue({ tags: [{ tag: 'cyberpunk', count: 1 }], item_tags: { 'mov-1': ['cyberpunk'] } });
		const delTagSpy = vi.spyOn(mediaApi, 'removeItemTag').mockResolvedValue([]);

		await mediaStore.addTag('mov-1', 'Cyberpunk');
		expect(addTagSpy).toHaveBeenCalledWith('mov-1', 'cyberpunk');
		expect(mediaStore.allTagNames).toContain('cyberpunk');

		mediaStore.selectedTag = 'cyberpunk';
		mediaStore.selectedYear = '2024';
		mediaStore.selectedResolution = '4K';
		mediaStore.selectedCodec = 'hevc';
		expect(mediaStore.filteredMovies.map((m) => m.id)).toEqual(['mov-1']);

		mediaStore.selectedCodec = 'av1';
		expect(mediaStore.filteredMovies.length).toBe(0);

		listTagSpy.mockResolvedValueOnce({ tags: [], item_tags: {} });
		await mediaStore.removeTag('mov-1', 'cyberpunk');
		expect(delTagSpy).toHaveBeenCalledWith('mov-1', 'cyberpunk');
		mediaStore.clearFilters();
		expect(mediaStore.hasActiveFilters).toBe(false);

		getSpy.mockRestore();
		addTagSpy.mockRestore();
		listTagSpy.mockRestore();
		delTagSpy.mockRestore();
	});

	it('manages collections, ordered playlists, stale cleanup, recommendations, and player queue launch', async () => {
		const samplePlaylist = {
			id: 'pl-1',
			profile_id: 'prof-1',
			name: 'Weekend Queue',
			description: 'Sequential marathon',
			media_domain: 'video',
			created_at: '2026-12-10T00:00:00Z',
			updated_at: '2026-12-10T00:00:00Z',
			item_count: 2,
			stale_count: 0,
			items: [
				{
					item_id: 'pli-1',
					media_id: 'mov-1',
					kind: 'movie',
					title: 'Interstellar Odyssey',
					subtitle: '2024 • Movie',
					version_id: 'v-4k',
					duration_secs: 7200,
					position: 0,
					available: true,
					added_at: '2026-12-10T00:00:00Z'
				},
				{
					item_id: 'pli-2',
					media_id: 'ep-1',
					kind: 'episode',
					title: 'Ghost in the Net',
					subtitle: 'S1 • E1',
					version_id: 'v-ep1',
					duration_secs: 2700,
					position: 1,
					available: true,
					added_at: '2026-12-10T00:01:00Z'
				}
			]
		};

		const postSpy = vi.spyOn(api, 'post').mockResolvedValueOnce({ ...samplePlaylist, items: [], item_count: 0 });
		const pl = await mediaApi.createPlaylist('Weekend Queue', 'Sequential marathon', 'video');
		expect(postSpy).toHaveBeenCalledWith('/api/v1/playlists', {
			name: 'Weekend Queue',
			description: 'Sequential marathon',
			media_domain: 'video'
		});
		expect(pl.id).toBe('pl-1');

		mediaStore.playlists = [samplePlaylist];
		const putSpy = vi.spyOn(api, 'put').mockResolvedValueOnce({
			...samplePlaylist,
			items: [samplePlaylist.items[1], samplePlaylist.items[0]]
		});

		await mediaStore.movePlaylistItem('pl-1', 0, 1);
		expect(putSpy).toHaveBeenCalledWith('/api/v1/playlists/pl-1/reorder', {
			item_ids: ['pli-2', 'pli-1']
		});
		expect(mediaStore.playlists[0].items.map((i) => i.item_id)).toEqual(['pli-2', 'pli-1']);

		const cleanSpy = vi.spyOn(mediaApi, 'cleanupPlaylist').mockResolvedValueOnce({
			playlist_id: 'pl-1',
			removed_count: 1,
			playlist: { ...samplePlaylist, stale_count: 0 }
		});
		await mediaStore.cleanupPlaylist('pl-1');
		expect(cleanSpy).toHaveBeenCalledWith('pl-1');

		const recSpy = vi.spyOn(api, 'get').mockResolvedValueOnce({
			seed_title: 'Interstellar Odyssey',
			top_genres: ['Sci-Fi'],
			reason: 'Because you watched Interstellar Odyssey',
			items: [
				{
					id: 'ser-1',
					kind: 'series',
					title: 'Cyberpunk Chronicles',
					subtitle: '1 Season(s)',
					genres: ['Sci-Fi'],
					community_rating: 9.0,
					poster_path: null,
					play_media_id: 'ep-1',
					play_version_id: null,
					duration_secs: 2700,
					match_reason: 'Because you watched Interstellar Odyssey · Sci-Fi'
				}
			]
		});
		await mediaStore.loadRecommendations();
		expect(recSpy).toHaveBeenCalledWith('/api/v1/media/recommendations?limit=16');
		expect(mediaStore.recommendations?.seed_title).toBe('Interstellar Odyssey');

		const playSpy = vi.spyOn(playerStore, 'loadAndPlay').mockResolvedValueOnce();
		await playerStore.startPlaylistQueue(
			'pl-1',
			'Weekend Queue',
			[
				{ mediaId: 'mov-1', versionId: 'v-4k', title: 'Interstellar Odyssey', subtitle: '2024 • Movie', durationSecs: 7200 },
				{ mediaId: 'ep-1', versionId: 'v-ep1', title: 'Ghost in the Net', subtitle: 'S1 • E1', durationSecs: 2700 }
			],
			0
		);
		expect(playerStore.activeQueueId).toBe('pl-1');
		expect(playerStore.activeQueueName).toBe('Weekend Queue');
		expect(playerStore.activeQueueItems.length).toBe(2);
		expect(playSpy).toHaveBeenCalledWith('mov-1', 'v-4k', 'Interstellar Odyssey', '2024 • Movie');
		playerStore.clearPlaylistQueue();
		expect(playerStore.activeQueueId).toBeNull();

		postSpy.mockRestore();
		putSpy.mockRestore();
		cleanSpy.mockRestore();
		recSpy.mockRestore();
		playSpy.mockRestore();
	});

	it('virtualizes 5,000+ photos cleanly, builds WebP thumbnail URLs, and clusters GPS map pins', async () => {
		const { buildTimelineVirtualRows, sliceVisibleRows, clusterMapPins } = await import(
			'../src/lib/utils/photoTimelineLayout'
		);

		vi.spyOn(api, 'getBaseUrl').mockReturnValue('http://127.0.0.1:8080');
		vi.spyOn(api, 'getAccessToken').mockReturnValue('tok411');

		expect(mediaApi.getPhotoThumbnailUrl('photo-1', 320)).toBe(
			'http://127.0.0.1:8080/api/v1/media/photos/photo-1/thumbnail?size=320&token=tok411'
		);
		expect(mediaApi.getPhotoThumbnailUrl('photo-1', 1080)).toBe(
			'http://127.0.0.1:8080/api/v1/media/photos/photo-1/thumbnail?size=1080&token=tok411'
		);

		const syntheticPhotos = Array.from({ length: 5000 }, (_, i) => {
			const day = (i % 28) + 1;
			const month = ((Math.floor(i / 28) % 12) + 1);
			const dd = String(day).padStart(2, '0');
			const mm = String(month).padStart(2, '0');
			return {
				id: `ph-${i}`,
				file_id: `/photos/img_${i}.jpg`,
				title: `Photo ${i}`,
				date_taken: `2025-${mm}-${dd}T12:00:00Z`,
				width: 1920,
				height: 1080,
				has_gps: i % 2 === 0,
				gps_latitude: i % 2 === 0 ? 35.6762 : null,
				gps_longitude: i % 2 === 0 ? 139.6503 : null
			};
		});

		const layout = buildTimelineVirtualRows(syntheticPhotos, 5, 190, 40);
		expect(layout.dayStarts.length).toBeGreaterThan(100);
		expect(layout.dayStarts[0].key).toBe('2025-12-28');

		const visibleMid = sliceVisibleRows(layout.rows, 24000, 640, 220);
		const renderedTiles = visibleMid.reduce(
			(sum, r) => sum + (r.kind === 'items' ? r.items.length : 0),
			0
		);
		expect(renderedTiles).toBeGreaterThan(10);
		expect(renderedTiles).toBeLessThanOrEqual(45);

		// Map clustering combines dense pins at zoom 2 and splits distant pins
		const clustered = clusterMapPins(
			[
				{ id: 'p1', title: 'Tokyo 1', lat: 35.67, lon: 139.65, width: 640, height: 480 },
				{ id: 'p2', title: 'Tokyo 2', lat: 35.69, lon: 139.69, width: 640, height: 480 },
				{ id: 'p3', title: 'Paris', lat: 48.85, lon: 2.35, width: 640, height: 480 }
			],
			2,
			900,
			500,
			35,
			60,
			46
		);
		const clusterTokyo = clustered.find((c) => c.kind === 'cluster');
		const singleParis = clustered.find((c) => c.kind === 'single');
		expect(clusterTokyo?.kind).toBe('cluster');
		if (clusterTokyo?.kind === 'cluster') expect(clusterTokyo.count).toBe(2);
		expect(singleParis?.kind).toBe('single');

		const getSpy = vi
			.spyOn(api, 'get')
			.mockResolvedValueOnce({ total: 1, gps_count: 1, buckets: [], photos: [syntheticPhotos[0]] })
			.mockResolvedValueOnce({
				total_geotagged: 1,
				pins: [{ id: 'ph-0', title: 'Photo 0', lat: 35.6762, lon: 139.6503, width: 640, height: 480 }]
			});
		await mediaStore.loadPhotoViews();
		expect(mediaStore.photoTimeline?.total).toBe(1);
		expect(mediaStore.photoMapPins.length).toBe(1);
		mediaStore.openPhotoOnMap('ph-0');
		expect(mediaStore.activeDomain).toBe('photos');
		expect(mediaStore.photoViewMode).toBe('map');
		expect(mediaStore.focusedMapPhotoId).toBe('ph-0');
		getSpy.mockRestore();
	});

	it('manages photo albums, batch selection, slideshow/editor launch, FormData edits, and ReadOnly root detection', async () => {
		const { isPathOnReadOnlyRoot } = await import('../src/lib/utils/photoTimelineLayout');

		const sampleRoots = [
			{
				root_id: 'r-rw',
				name: 'Pictures RW',
				path: 'D:\\Pictures',
				canonical_host_path: 'D:\\Pictures',
				storage_class: 'LocalDisk',
				access_mode: 'ReadWrite',
				status: 'Active',
				total_bytes: 1000,
				used_bytes: 100,
				available_bytes: 900,
				usage_percentage: 10,
				versioning_enabled: true,
				created_at: 0,
				updated_at: 0
			},
			{
				root_id: 'r-ro',
				name: 'Archive RO',
				path: 'D:\\Pictures\\ArchiveRO',
				canonical_host_path: 'D:\\Pictures\\ArchiveRO',
				storage_class: 'LocalDisk',
				access_mode: 'ReadOnly',
				status: 'Active',
				total_bytes: 1000,
				used_bytes: 100,
				available_bytes: 900,
				usage_percentage: 10,
				versioning_enabled: false,
				created_at: 0,
				updated_at: 0
			}
		] as any;

		expect(isPathOnReadOnlyRoot('D:\\Pictures\\trip.jpg', sampleRoots)).toBe(false);
		expect(isPathOnReadOnlyRoot('D:\\Pictures\\ArchiveRO\\locked.jpg', sampleRoots)).toBe(true);

		const sampleAlbum = {
			id: 'alb-1',
			profile_id: 'prof-1',
			name: 'Tokyo Trip',
			description: 'Highlights',
			cover_photo_id: 'ph-1',
			created_at: '100',
			updated_at: '100',
			photo_count: 1,
			photos: [{ id: 'ph-1', file_id: 'D:\\Pictures\\trip.jpg', title: 'Shibuya', width: 640, height: 480 }]
		};

		const postSpy = vi.spyOn(api, 'post').mockResolvedValueOnce(sampleAlbum).mockResolvedValueOnce({
			tagged_count: 1,
			tag: 'travel'
		});
		const created = await mediaStore.createPhotoAlbum('Tokyo Trip', 'Highlights', ['ph-1']);
		expect(postSpy).toHaveBeenCalledWith('/api/v1/photos/albums', {
			name: 'Tokyo Trip',
			description: 'Highlights',
			photo_ids: ['ph-1']
		});
		expect(created?.id).toBe('alb-1');
		expect(mediaStore.photoAlbums.length).toBeGreaterThan(0);

		mediaStore.photos = sampleAlbum.photos;
		mediaStore.togglePhotoSelection('ph-1');
		expect(mediaStore.photoSelectMode).toBe(true);
		expect(mediaStore.selectedPhotoIds).toEqual(['ph-1']);

		const loadTagSpy = vi.spyOn(mediaStore, 'loadTags').mockResolvedValueOnce();
		const tagOk = await mediaStore.batchTagSelectedPhotos('Travel');
		expect(tagOk).toBe(true);
		expect(postSpy).toHaveBeenLastCalledWith('/api/v1/photos/batch/tag', {
			photo_ids: ['ph-1'],
			tag: 'travel'
		});

		const reqSpy = vi.spyOn(api, 'request').mockResolvedValueOnce({
			saved_mode: 'copy',
			photo: { id: 'ph-copy', file_id: 'D:\\Pictures\\trip.edited.jpg', title: 'trip edited', width: 640, height: 480 },
			versions: []
		});
		const editRes = await mediaApi.savePhotoEdit('ph-1', new Blob(['jpgdata'], { type: 'image/jpeg' }), 'copy', 'jpg');
		expect(reqSpy).toHaveBeenCalledTimes(1);
		expect(editRes.saved_mode).toBe('copy');

		mediaStore.openSlideshow(sampleAlbum.photos, 0);
		expect(mediaStore.isSlideshowOpen).toBe(true);
		mediaStore.closeSlideshow();
		expect(mediaStore.isSlideshowOpen).toBe(false);

		mediaStore.openPhotoEditor(sampleAlbum.photos[0]);
		expect(mediaStore.editingPhoto?.id).toBe('ph-1');
		mediaStore.closePhotoEditor();
		expect(mediaStore.editingPhoto).toBeNull();

		mediaStore.clearPhotoSelection();
		expect(mediaStore.selectedPhotoIds.length).toBe(0);

		postSpy.mockRestore();
		loadTagSpy.mockRestore();
		reqSpy.mockRestore();
	});

	it('wires local privacy-first AI status, offline indexing, semantic search, and people cluster naming', async () => {
		const statusPayload = {
			enabled: true,
			provider: 'Local Embedded',
			onnx_models_detected: ['vision_scene.onnx'],
			zero_outbound_network: true,
			estimated_ai_ram_mb: 18.2,
			governor: {
				active_playback_sessions: 0,
				is_yielding_to_playback: false,
				total_preemptions: 0,
				active_inference_tasks: 0,
				memory_cap_mb: 1536,
				worker_threads_cap: 2
			},
			worker: {
				is_indexing: false,
				queue_depth: 0,
				processed_photos: 2,
				skipped_photos: 0,
				preempted_count: 0,
				last_engine_mode: 'onnx+vision'
			},
			stats: {
				indexed_photos: 2,
				total_tags: 4,
				total_faces: 1,
				total_clusters: 1,
				estimated_ram_bytes: 5120
			}
		};

		const person = {
			person_id: 'person-abc123',
			name: null,
			representative_photo_id: 'ph-beach',
			representative_bbox_json: '{"x":0.2,"y":0.2,"width":0.2,"height":0.2}',
			photo_count: 1,
			face_count: 1,
			photo_ids: ['ph-beach'],
			updated_at: '100'
		};

		const getSpy = vi
			.spyOn(api, 'get')
			.mockResolvedValueOnce(statusPayload)
			.mockResolvedValueOnce({ enabled: true, total_people: 1, people: [person] })
			.mockResolvedValueOnce({
				query: 'beach',
				total: 1,
				hits: [
					{
						photo: { id: 'ph-beach', file_id: '/photos/beach.jpg', title: 'Beach Day', width: 640, height: 480 },
						score: 0.91,
						semantic_score: 0.72,
						tags: ['beach', 'sky'],
						matched_people: ['Alex'],
						engine_mode: 'onnx+vision'
					}
				]
			});
		const putSpy = vi.spyOn(api, 'put').mockResolvedValueOnce({ person_id: 'person-abc123', name: 'Alex' });
		const postSpy = vi.spyOn(api, 'post').mockResolvedValueOnce({ status: 'completed', queued_count: 2 });

		await mediaStore.loadAiWorkspace();
		expect(mediaStore.aiStatus?.enabled).toBe(true);
		expect(mediaStore.aiPeople.length).toBe(1);

		await mediaStore.renamePersonCluster('person-abc123', 'Alex');
		expect(putSpy).toHaveBeenCalledWith('/api/v1/photos/people/person-abc123', { name: 'Alex' });
		expect(mediaStore.aiPeople[0].name).toBe('Alex');

		await mediaStore.runAiSemanticSearch('beach');
		expect(getSpy).toHaveBeenCalledWith('/api/v1/ai/search?q=beach&limit=25');
		expect(mediaStore.aiSearchHits.length).toBe(1);
		expect(mediaStore.aiSearchHits[0].tags).toContain('beach');

		await mediaApi.triggerAiIndex(false, true);
		expect(postSpy).toHaveBeenCalledWith('/api/v1/ai/index', { force: false, sync: true });

		getSpy.mockRestore();
		putSpy.mockRestore();
		postSpy.mockRestore();
	});

	it('updates Continue Watching in real time from per-profile WebSocket deltas (Subphase 4.2.3)', () => {
		mediaStore.setActiveProfile('prof_alice', 'acc_alice');
		mediaStore.continueWatching = [];
		mediaStore.watchHistory = [];

		// Simulate WebSocket ServerMessage::Event delivery from wsClient
		(wsClient as unknown as { handleMessage: (d: string) => void }).handleMessage(
			JSON.stringify({
				type: 'Event',
				data: {
					topic: 'watch_progress:prof_alice',
					timestamp_ms: Date.now(),
					type: 'WatchProgressDelta',
					payload: {
						account_id: 'acc_alice',
						profile_id: 'prof_alice',
						media_id: 'mov-ws-1',
						position_secs: 650,
						duration_secs: 7200,
						progress_ratio: 650 / 7200,
						state: 'InProgress',
						play_count: 0,
						last_played_at: '2026-12-12T12:00:00Z',
						device_id: 'android_tv_1',
						subtitle_enabled: false,
						removed: false
					}
				}
			})
		);

		expect(mediaStore.continueWatching.length).toBe(1);
		expect(mediaStore.continueWatching[0].media_id).toBe('mov-ws-1');
		expect(mediaStore.continueWatching[0].position_secs).toBe(650);

		// Different profile delta must be ignored when active profile differs
		mediaStore.applyWatchProgressDelta({
			profile_id: 'prof_kid',
			media_id: 'mov-kid-only',
			position_secs: 120,
			duration_secs: 1800,
			state: 'InProgress'
		});
		expect(mediaStore.continueWatching.some((w) => w.media_id === 'mov-kid-only')).toBe(false);

		// Marking completed removes from Continue Watching while retaining Watch History
		mediaStore.applyWatchProgressDelta({
			profile_id: 'prof_alice',
			media_id: 'mov-ws-1',
			position_secs: 7100,
			duration_secs: 7200,
			progress_ratio: 0.986,
			state: 'Completed',
			play_count: 1
		});
		expect(mediaStore.continueWatching.length).toBe(0);
		expect(mediaStore.isCompleted('mov-ws-1')).toBe(true);

		// Tombstone removal clears history too
		mediaStore.applyWatchProgressDelta({
			profile_id: 'prof_alice',
			media_id: 'mov-ws-1',
			state: 'Unplayed',
			removed: true
		});
		expect(mediaStore.getProgressRecord('mov-ws-1')).toBeUndefined();

		mediaStore.setActiveProfile(null, null);
	});
});
