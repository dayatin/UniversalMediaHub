import { describe, it, expect, vi, beforeEach } from 'vitest';
import { mediaStore } from '../src/lib/stores/media.svelte';
import { mediaApi } from '../src/lib/api/media';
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
});
