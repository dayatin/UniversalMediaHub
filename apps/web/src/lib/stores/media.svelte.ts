/**
 * Reactive Svelte 5 store for Media Library and Watch History (`FR-MED-001`..`008`).
 */

import { mediaApi } from '../api/media';
import { toast } from './toast.svelte';
import type {
	Movie,
	Series,
	Track,
	Photo,
	Episode,
	WatchProgress,
	ScannerProgress,
	ScanRequest,
	MediaVersion
} from '../types/media';

export type MediaDomainTab = 'all' | 'movies' | 'series' | 'episodes' | 'music' | 'photos';
export type MediaViewMode = 'grid' | 'list';

export interface FlattenedEpisodeItem {
	series: Series;
	episode: Episode;
}

export class MediaStore {
	activeDomain = $state<MediaDomainTab>('movies');
	viewMode = $state<MediaViewMode>('grid');
	movies = $state<Movie[]>([]);
	series = $state<Series[]>([]);
	tracks = $state<Track[]>([]);
	photos = $state<Photo[]>([]);
	continueWatching = $state<WatchProgress[]>([]);
	nextUp = $state<Episode[]>([]);
	scannerProgress = $state<ScannerProgress | null>(null);
	isScanning = $state<boolean>(false);
	isLoading = $state<boolean>(false);
	searchQuery = $state<string>('');
	selectedGenre = $state<string>('');
	selectedMovie = $state<Movie | null>(null);
	selectedSeries = $state<Series | null>(null);
	selectedPhoto = $state<Photo | null>(null);
	watchHistory = $state<WatchProgress[]>([]);
	isScannerModalOpen = $state<boolean>(false);

	private pollTimer: ReturnType<typeof setInterval> | null = null;

	// Derived filtered lists
	filteredMovies = $derived.by(() => {
		let list = this.movies;
		if (this.selectedGenre) {
			const target = this.selectedGenre.toLowerCase();
			list = list.filter((m) => m.genres.some((g) => g.toLowerCase() === target));
		}
		if (this.searchQuery.trim()) {
			const q = this.searchQuery.toLowerCase().trim();
			list = list.filter(
				(m) =>
					m.title.toLowerCase().includes(q) ||
					m.sort_title.toLowerCase().includes(q) ||
					m.directors.some((d) => d.toLowerCase().includes(q)) ||
					m.cast.some((c) => c.name.toLowerCase().includes(q))
			);
		}
		return list;
	});

	filteredSeries = $derived.by(() => {
		let list = this.series;
		if (this.selectedGenre) {
			const target = this.selectedGenre.toLowerCase();
			list = list.filter((s) => s.genres.some((g) => g.toLowerCase() === target));
		}
		if (this.searchQuery.trim()) {
			const q = this.searchQuery.toLowerCase().trim();
			list = list.filter(
				(s) =>
					s.title.toLowerCase().includes(q) ||
					s.sort_title.toLowerCase().includes(q) ||
					(s.network && s.network.toLowerCase().includes(q))
			);
		}
		return list;
	});

	filteredTracks = $derived.by(() => {
		let list = this.tracks;
		if (this.searchQuery.trim()) {
			const q = this.searchQuery.toLowerCase().trim();
			list = list.filter(
				(t) =>
					t.title.toLowerCase().includes(q) ||
					t.artist.toLowerCase().includes(q) ||
					t.album.toLowerCase().includes(q)
			);
		}
		return list;
	});

	filteredPhotos = $derived.by(() => {
		let list = this.photos;
		if (this.searchQuery.trim()) {
			const q = this.searchQuery.toLowerCase().trim();
			list = list.filter((p) => p.title.toLowerCase().includes(q));
		}
		return list;
	});

	filteredEpisodes = $derived.by<FlattenedEpisodeItem[]>(() => {
		const out: FlattenedEpisodeItem[] = [];
		const q = this.searchQuery.toLowerCase().trim();
		const targetGenre = this.selectedGenre.toLowerCase();

		for (const s of this.series) {
			if (targetGenre && !s.genres.some((g) => g.toLowerCase() === targetGenre)) {
				continue;
			}
			const seasons = [...(s.seasons ?? [])].sort((a, b) => a.season_number - b.season_number);
			for (const season of seasons) {
				const eps = [...(season.episodes ?? [])].sort(
					(a, b) => a.episode_number - b.episode_number
				);
				for (const ep of eps) {
					if (
						q &&
						!ep.title.toLowerCase().includes(q) &&
						!s.title.toLowerCase().includes(q) &&
						!`s${ep.season_number}e${ep.episode_number}`.includes(q)
					) {
						continue;
					}
					out.push({ series: s, episode: ep });
				}
			}
		}
		return out;
	});

	allGenres = $derived.by(() => {
		const set = new Set<string>();
		for (const m of this.movies) {
			for (const g of m.genres) set.add(g);
		}
		for (const s of this.series) {
			for (const g of s.genres) set.add(g);
		}
		return Array.from(set).sort();
	});

	featuredItem = $derived.by(() => {
		if (this.movies.length > 0) {
			return this.movies[0];
		}
		return null;
	});

	/**
	 * Formats runtime duration in seconds into human-readable label.
	 */
	formatDuration(secs: number): string {
		if (secs <= 0) return '0m';
		const hours = Math.floor(secs / 3600);
		const minutes = Math.floor((secs % 3600) / 60);
		const seconds = secs % 60;

		if (hours > 0) {
			return minutes > 0 ? `${hours}h ${minutes}m` : `${hours}h`;
		}
		if (minutes > 0) {
			return seconds > 0 ? `${minutes}m ${seconds}s` : `${minutes}m`;
		}
		return `${seconds}s`;
	}

	/**
	 * Resolves highest resolution and HDR badge label from available versions (`FR-MED-005`).
	 */
	getResolutionBadge(versions: MediaVersion[]): string {
		if (!versions || versions.length === 0) return '';
		const bestVersion = versions[0];
		const res = bestVersion.resolution || '';
		const hdr = bestVersion.hdr && bestVersion.hdr !== 'Sdr' && bestVersion.hdr !== 'None' ? ` ${bestVersion.hdr}` : '';
		return `${res}${hdr}`.trim();
	}

	/**
	 * Loads primary dashboard datasets (Continue Watching, Next Up, Movies, Series).
	 */
	async loadDashboard(): Promise<void> {
		this.isLoading = true;
		try {
			const [movies, series, tracks, photos, continueWatching, nextUp, history] = await Promise.all([
				mediaApi.listMovies().catch(() => []),
				mediaApi.listSeries().catch(() => []),
				mediaApi.listTracks().catch(() => []),
				mediaApi.listPhotos().catch(() => []),
				mediaApi.getContinueWatching().catch(() => []),
				mediaApi.getNextUp().catch(() => []),
				mediaApi.getWatchHistory().catch(() => [])
			]);

			this.movies = movies;
			this.series = series;
			this.tracks = tracks;
			this.photos = photos;
			this.continueWatching = continueWatching;
			this.nextUp = nextUp;
			this.watchHistory = history;

			// Automatically switch to the first populated media domain when Movies is empty
			if (this.activeDomain === 'movies' && movies.length === 0) {
				if (series.length > 0) this.activeDomain = 'series';
				else if (tracks.length > 0) this.activeDomain = 'music';
				else if (photos.length > 0) this.activeDomain = 'photos';
			}
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to load media catalog: ' + msg);
		} finally {
			this.isLoading = false;
		}
	}

	/**
	 * Loads all movies.
	 */
	async loadMovies(): Promise<void> {
		try {
			this.movies = await mediaApi.listMovies();
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to load movies: ' + msg);
		}
	}

	/**
	 * Loads all television series.
	 */
	async loadSeries(): Promise<void> {
		try {
			this.series = await mediaApi.listSeries();
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to load series: ' + msg);
		}
	}

	/**
	 * Loads music tracks.
	 */
	async loadTracks(): Promise<void> {
		try {
			this.tracks = await mediaApi.listTracks();
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to load music tracks: ' + msg);
		}
	}

	/**
	 * Loads photographs.
	 */
	async loadPhotos(): Promise<void> {
		try {
			this.photos = await mediaApi.listPhotos();
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to load photos: ' + msg);
		}
	}

	/**
	 * Triggers a media library indexing scan and polls status until complete.
	 */
	async triggerScan(payload?: ScanRequest): Promise<void> {
		this.isScanning = true;
		try {
			const res = await mediaApi.triggerScan(payload);
			toast.info(res.message || 'Media library indexing scan initiated');
			await this.pollScannerStatus();
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to start media scan: ' + msg);
			this.isScanning = false;
		}
	}

	/**
	 * Polls the scanner endpoint to update scan progress.
	 */
	async pollScannerStatus(): Promise<void> {
		try {
			const status = await mediaApi.getScanStatus();
			this.scannerProgress = status;

			const phase = typeof status.phase === 'string' ? status.phase : 'Failed';
			if (phase === 'Completed' || phase === 'Cancelled' || phase.startsWith('Failed') || phase === 'Idle') {
				this.isScanning = false;
				this.stopScannerPolling();
				if (phase === 'Completed') {
					toast.success(`Media scan complete: ${status.total_probed} probed, ${status.total_skipped} skipped`);
					await this.loadDashboard();
				}
			} else {
				if (!this.pollTimer) {
					this.pollTimer = setInterval(() => void this.pollScannerStatus(), 1500);
				}
			}
		} catch (err: unknown) {
			this.stopScannerPolling();
			this.isScanning = false;
		}
	}

	/**
	 * Cleans up polling timer.
	 */
	stopScannerPolling(): void {
		if (this.pollTimer) {
			clearInterval(this.pollTimer);
			this.pollTimer = null;
		}
	}

	/**
	 * Selects an item for details modal/drawer.
	 */
	selectMovie(movie: Movie | null): void {
		this.selectedMovie = movie;
	}

	selectSeries(series: Series | null): void {
		this.selectedSeries = series;
	}

	selectPhoto(photo: Photo | null): void {
		this.selectedPhoto = photo;
	}

	getProgressRecord(mediaId: string): WatchProgress | undefined {
		return this.watchHistory.find((w) => w.media_id === mediaId);
	}

	isCompleted(mediaId: string): boolean {
		return this.getProgressRecord(mediaId)?.state === 'Completed';
	}

	getProgressRatio(mediaId: string): number {
		return this.getProgressRecord(mediaId)?.progress_ratio ?? 0;
	}

	async refreshWatchState(): Promise<void> {
		const [continueWatching, nextUp, history] = await Promise.all([
			mediaApi.getContinueWatching().catch(() => this.continueWatching),
			mediaApi.getNextUp().catch(() => this.nextUp),
			mediaApi.getWatchHistory().catch(() => this.watchHistory)
		]);
		this.continueWatching = continueWatching;
		this.nextUp = nextUp;
		this.watchHistory = history;
	}

	async markPlayed(mediaId: string, durationSecs = 1): Promise<void> {
		try {
			await mediaApi.markCompleted({
				media_id: mediaId,
				duration_secs: Math.max(1, Math.round(durationSecs))
			});
			await this.refreshWatchState();
			toast.success('Marked as Played', 'Updated watch history status');
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to mark as played: ' + msg);
		}
	}

	async markUnplayed(mediaId: string): Promise<void> {
		try {
			await mediaApi.markUnplayed(mediaId);
			await this.refreshWatchState();
			toast.info('Marked as Unplayed', 'Watch progress has been reset');
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to reset watch status: ' + msg);
		}
	}

	openScannerModal(): void {
		this.isScannerModalOpen = true;
		void this.pollScannerStatus();
	}

	closeScannerModal(): void {
		this.isScannerModalOpen = false;
	}
}

export const mediaStore = new MediaStore();
