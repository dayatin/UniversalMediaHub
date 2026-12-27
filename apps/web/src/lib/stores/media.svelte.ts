/**
 * Reactive Svelte 5 store for Media Library and Watch History (`FR-MED-001`..`008`).
 */

import { mediaApi } from '../api/media';
import { wsClient } from '../api/ws';
import { toast } from './toast.svelte';
import type {
	Movie,
	Series,
	Track,
	Photo,
	PhotoAlbum,
	PhotoMapPin,
	PhotoTimelineResponse,
	AiStatusResponse,
	AiSemanticHit,
	AiPersonCluster,
	Episode,
	WatchProgress,
	ScannerProgress,
	ScanRequest,
	MediaVersion,
	FavoriteEntry,
	MediaTagSummary,
	UnifiedSearchResponse,
	MediaCollection,
	MediaPlaylist,
	RecommendationsResponse
} from '../types/media';

export type MediaDomainTab = 'all' | 'movies' | 'series' | 'episodes' | 'playlists' | 'music' | 'photos';
export type MediaViewMode = 'grid' | 'list';
export type PhotoViewMode = 'timeline' | 'map' | 'albums' | 'people';

export interface FlattenedEpisodeItem {
	series: Series;
	episode: Episode;
}

export interface SpotlightItem {
	kind: 'movie' | 'series';
	id: string;
	playMediaId: string;
	playVersionId?: string;
	title: string;
	subtitle: string;
	tagline?: string | null;
	overview?: string | null;
	year?: number | null;
	durationSecs?: number;
	resolutionBadge: string;
	contentRating: string;
	communityRating?: number | null;
	genres: string[];
	artworkUrl: string;
	movie?: Movie;
	series?: Series;
}

export interface CatalogCollectionEntry {
	kind: 'movie' | 'series';
	id: string;
	title: string;
	subtitle: string;
	posterUrl: string;
	aspectClass: string;
	resolutionBadge: string;
	communityRating?: number | null;
	progressRatio: number;
	isCompleted: boolean;
	timestampScore: number;
	movie?: Movie;
	series?: Series;
}

export class MediaStore {
	activeDomain = $state<MediaDomainTab>('all');
	viewMode = $state<MediaViewMode>('grid');
	photoViewMode = $state<PhotoViewMode>('timeline');
	movies = $state<Movie[]>([]);
	series = $state<Series[]>([]);
	tracks = $state<Track[]>([]);
	photos = $state<Photo[]>([]);
	photoTimeline = $state<PhotoTimelineResponse | null>(null);
	photoMapPins = $state<PhotoMapPin[]>([]);
	photoAlbums = $state<PhotoAlbum[]>([]);
	activeAlbumId = $state<string | null>(null);
	photoSelectMode = $state<boolean>(false);
	selectedPhotoIds = $state<string[]>([]);
	isSlideshowOpen = $state<boolean>(false);
	slideshowPhotos = $state<Photo[]>([]);
	slideshowStartIndex = $state<number>(0);
	editingPhoto = $state<Photo | null>(null);
	focusedMapPhotoId = $state<string | null>(null);
	aiStatus = $state<AiStatusResponse | null>(null);
	aiPeople = $state<AiPersonCluster[]>([]);
	aiSearchQuery = $state<string>('');
	aiSearchHits = $state<AiSemanticHit[]>([]);
	isAiIndexing = $state<boolean>(false);
	selectedPersonId = $state<string | null>(null);
	selectedPersonPhotos = $state<Photo[]>([]);
	continueWatching = $state<WatchProgress[]>([]);
	nextUp = $state<Episode[]>([]);
	favorites = $state<FavoriteEntry[]>([]);
	scannerProgress = $state<ScannerProgress | null>(null);
	isScanning = $state<boolean>(false);
	isLoading = $state<boolean>(false);
	searchQuery = $state<string>('');
	selectedGenre = $state<string>('');
	selectedYear = $state<string>('');
	selectedResolution = $state<string>('');
	selectedCodec = $state<string>('');
	selectedTag = $state<string>('');
	availableTags = $state<MediaTagSummary[]>([]);
	itemTagsMap = $state<Record<string, string[]>>({});
	searchElapsedMs = $state<number | null>(null);
	searchEngine = $state<string>('');
	selectedMovie = $state<Movie | null>(null);
	selectedSeries = $state<Series | null>(null);
	selectedPhoto = $state<Photo | null>(null);
	watchHistory = $state<WatchProgress[]>([]);
	collections = $state<MediaCollection[]>([]);
	playlists = $state<MediaPlaylist[]>([]);
	recommendations = $state<RecommendationsResponse | null>(null);
	isAddToListModalOpen = $state<boolean>(false);
	addToListTarget = $state<{ mediaId: string; kind: string; title: string } | null>(null);
	isScannerModalOpen = $state<boolean>(false);

	private pollTimer: ReturnType<typeof setInterval> | null = null;
	activeProfileId = $state<string | null>(null);
	activeAccountId = $state<string | null>(null);

	constructor() {
		wsClient.subscribe('watch_progress:*', (payload) => {
			this.applyWatchProgressDelta(payload);
		});
	}

	setActiveProfile(profileId: string | null, accountId: string | null = null): void {
		this.activeProfileId = profileId;
		this.activeAccountId = accountId;
	}

	/**
	 * Applies an incoming per-profile WatchProgress delta immediately (`Subphase 4.2.3`)
	 * so "Continue Watching" updates across devices without waiting for REST refreshes.
	 */
	applyWatchProgressDelta(raw: unknown): void {
		if (!raw || typeof raw !== 'object') return;
		const delta = raw as Partial<WatchProgress> & {
			removed?: boolean;
			account_id?: string | null;
		};
		if (!delta.media_id) return;

		if (
			this.activeProfileId &&
			delta.profile_id &&
			delta.profile_id !== this.activeProfileId &&
			delta.profile_id !== this.activeAccountId &&
			delta.profile_id !== 'default'
		) {
			return;
		}

		const mediaId = delta.media_id;
		if (delta.removed || delta.state === 'Unplayed') {
			this.continueWatching = this.continueWatching.filter((w) => w.media_id !== mediaId);
			this.watchHistory = this.watchHistory.filter((w) => w.media_id !== mediaId);
			return;
		}

		const existing = this.watchHistory.find((w) => w.media_id === mediaId);
		const duration = delta.duration_secs ?? existing?.duration_secs ?? 0;
		const position = delta.position_secs ?? existing?.position_secs ?? 0;
		const nextRecord: WatchProgress = {
			media_id: mediaId,
			profile_id: delta.profile_id ?? existing?.profile_id ?? this.activeProfileId ?? 'default',
			position_secs: position,
			duration_secs: duration,
			state: delta.state ?? existing?.state ?? 'InProgress',
			progress_ratio:
				delta.progress_ratio ?? (duration > 0 ? Math.min(1, Math.max(0, position / duration)) : 0),
			play_count: delta.play_count ?? existing?.play_count ?? 0,
			last_played_at: delta.last_played_at ?? existing?.last_played_at ?? new Date().toISOString(),
			device_id: delta.device_id ?? existing?.device_id ?? null,
			selected_audio_stream: delta.selected_audio_stream ?? existing?.selected_audio_stream ?? null,
			selected_subtitle_stream:
				delta.selected_subtitle_stream ?? existing?.selected_subtitle_stream ?? null,
			subtitle_enabled: delta.subtitle_enabled ?? existing?.subtitle_enabled ?? false
		};

		this.watchHistory = [nextRecord, ...this.watchHistory.filter((w) => w.media_id !== mediaId)];
		if (nextRecord.state === 'InProgress' && !mediaId.startsWith('sess_')) {
			this.continueWatching = [
				nextRecord,
				...this.continueWatching.filter((w) => w.media_id !== mediaId && !w.media_id.startsWith('sess_'))
			];
		} else {
			this.continueWatching = this.continueWatching.filter((w) => w.media_id !== mediaId && !w.media_id.startsWith('sess_'));
		}
	}

	// Derived filtered lists
	hasActiveFilters = $derived.by(() =>
		Boolean(
			this.searchQuery.trim() ||
				this.selectedGenre ||
				this.selectedYear ||
				this.selectedResolution ||
				this.selectedCodec ||
				this.selectedTag
		)
	);

	private matchesResolution(versions: MediaVersion[] | undefined, targetRes: string): boolean {
		if (!targetRes) return true;
		if (!versions || versions.length === 0) return false;
		const norm = targetRes.toLowerCase();
		return versions.some((v) => this.normalizeResolutionLabel(v.resolution).toLowerCase() === norm);
	}

	private matchesCodec(versions: MediaVersion[] | undefined, targetCodec: string): boolean {
		if (!targetCodec) return true;
		if (!versions || versions.length === 0) return false;
		const norm = targetCodec.toLowerCase();
		return versions.some((v) => (v.video_codec || '').toLowerCase() === norm);
	}

	private matchesTag(entityId: string, targetTag: string): boolean {
		if (!targetTag) return true;
		const norm = targetTag.toLowerCase();
		const tags = this.itemTagsMap[entityId] ?? [];
		return tags.some((t) => t.toLowerCase() === norm);
	}

	normalizeResolutionLabel(raw: string | unknown): string {
		if (typeof raw !== 'string') {
			if (raw && typeof raw === 'object' && 'ResOther' in raw) {
				const dims = (raw as { ResOther?: [number, number] }).ResOther;
				if (Array.isArray(dims) && dims.length >= 2) {
					if (dims[1] >= 2160) return '4K';
					if (dims[1] >= 1080) return '1080p';
					if (dims[1] >= 720) return '720p';
					return `${dims[1]}p`;
				}
			}
			return '';
		}
		const trimmed = raw.trim();
		if (/^Uhd4k$/i.test(trimmed) || /2160p/i.test(trimmed) || /^4k$/i.test(trimmed)) return '4K';
		if (/4320p|8k/i.test(trimmed)) return '8K';
		const m = trimmed.match(/^(?:Res|Sd|Hd|Fhd)(\d+p)$/i);
		return m ? m[1] : trimmed;
	}

	normalizeGenreLabel(raw: string): string {
		const trimmed = (raw || '').trim();
		const map: Record<string, string> = {
			scifi: 'Sci-Fi',
			'sci-fi': 'Sci-Fi',
			hiphop: 'Hip-Hop',
			'hip-hop': 'Hip-Hop',
			kpop: 'K-Pop',
			'k-pop': 'K-Pop',
			lofi: 'Lo-Fi',
			'lo-fi': 'Lo-Fi',
			randb: 'R&B',
			'r&b': 'R&B'
		};
		const key = trimmed.toLowerCase();
		return map[key] ?? trimmed;
	}

	private matchesGenre(genres: string[], selected: string): boolean {
		const norm = (s: string) => s.toLowerCase().replace(/[\s-&]+/g, '');
		const target = norm(selected);
		return genres.some((g) => norm(g) === target);
	}

	filteredMovies = $derived.by(() => {
		let list = this.movies;
		if (this.selectedGenre) {
			list = list.filter((m) => this.matchesGenre(m.genres, this.selectedGenre));
		}
		if (this.selectedYear) {
			const yr = Number(this.selectedYear);
			list = list.filter((m) => m.release_year === yr);
		}
		if (this.selectedResolution) {
			list = list.filter((m) => this.matchesResolution(m.versions, this.selectedResolution));
		}
		if (this.selectedCodec) {
			list = list.filter((m) => this.matchesCodec(m.versions, this.selectedCodec));
		}
		if (this.selectedTag) {
			list = list.filter((m) => this.matchesTag(m.id, this.selectedTag));
		}
		if (this.searchQuery.trim()) {
			const q = this.searchQuery.toLowerCase().trim();
			list = list.filter(
				(m) =>
					m.title.toLowerCase().includes(q) ||
					m.sort_title.toLowerCase().includes(q) ||
					(m.overview && m.overview.toLowerCase().includes(q)) ||
					m.directors.some((d) => d.toLowerCase().includes(q)) ||
					m.cast.some((c) => c.name.toLowerCase().includes(q)) ||
					(this.itemTagsMap[m.id] ?? []).some((t) => t.toLowerCase().includes(q))
			);
		}
		return list;
	});

	filteredSeries = $derived.by(() => {
		let list = this.series;
		if (this.selectedGenre) {
			list = list.filter((s) => this.matchesGenre(s.genres, this.selectedGenre));
		}
		if (this.selectedYear) {
			const yr = Number(this.selectedYear);
			list = list.filter((s) => s.first_aired_year === yr);
		}
		if (this.selectedResolution) {
			list = list.filter((s) =>
				s.seasons.some((sec) =>
					sec.episodes.some((ep) => this.matchesResolution(ep.versions, this.selectedResolution))
				)
			);
		}
		if (this.selectedCodec) {
			list = list.filter((s) =>
				s.seasons.some((sec) =>
					sec.episodes.some((ep) => this.matchesCodec(ep.versions, this.selectedCodec))
				)
			);
		}
		if (this.selectedTag) {
			list = list.filter((s) => this.matchesTag(s.id, this.selectedTag));
		}
		if (this.searchQuery.trim()) {
			const q = this.searchQuery.toLowerCase().trim();
			list = list.filter(
				(s) =>
					s.title.toLowerCase().includes(q) ||
					s.sort_title.toLowerCase().includes(q) ||
					(s.overview && s.overview.toLowerCase().includes(q)) ||
					(s.network && s.network.toLowerCase().includes(q)) ||
					(this.itemTagsMap[s.id] ?? []).some((t) => t.toLowerCase().includes(q))
			);
		}
		return list;
	});

	filteredTracks = $derived.by(() => {
		let list = this.tracks;
		if (this.selectedGenre) {
			list = list.filter((t) => this.matchesGenre(t.genres, this.selectedGenre));
		}
		if (this.selectedYear) {
			const yr = Number(this.selectedYear);
			list = list.filter((t) => t.release_year === yr);
		}
		if (this.selectedTag) {
			list = list.filter((t) => this.matchesTag(t.id, this.selectedTag));
		}
		if (this.searchQuery.trim()) {
			const q = this.searchQuery.toLowerCase().trim();
			list = list.filter(
				(t) =>
					t.title.toLowerCase().includes(q) ||
					t.artist.toLowerCase().includes(q) ||
					t.album.toLowerCase().includes(q) ||
					(this.itemTagsMap[t.id] ?? []).some((tg) => tg.toLowerCase().includes(q))
			);
		}
		return list;
	});

	filteredPhotos = $derived.by(() => {
		let list = this.photos;
		if (this.selectedYear) {
			const yr = this.selectedYear;
			list = list.filter((p) => (p.date_taken || '').startsWith(yr));
		}
		if (this.selectedTag) {
			list = list.filter((p) => this.matchesTag(p.id, this.selectedTag));
		}
		if (this.searchQuery.trim()) {
			const q = this.searchQuery.toLowerCase().trim();
			list = list.filter(
				(p) =>
					p.title.toLowerCase().includes(q) ||
					(p.date_taken && p.date_taken.toLowerCase().includes(q)) ||
					(p.camera_make && p.camera_make.toLowerCase().includes(q)) ||
					(p.camera_model && p.camera_model.toLowerCase().includes(q)) ||
					(p.lens_model && p.lens_model.toLowerCase().includes(q)) ||
					(this.itemTagsMap[p.id] ?? []).some((tg) => tg.toLowerCase().includes(q))
			);
		}
		return list;
	});

	filteredEpisodes = $derived.by<FlattenedEpisodeItem[]>(() => {
		const out: FlattenedEpisodeItem[] = [];
		const q = this.searchQuery.toLowerCase().trim();

		for (const s of this.series) {
			if (this.selectedGenre && !this.matchesGenre(s.genres, this.selectedGenre)) {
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
			for (const g of m.genres) set.add(this.normalizeGenreLabel(g));
		}
		for (const s of this.series) {
			for (const g of s.genres) set.add(this.normalizeGenreLabel(g));
		}
		for (const t of this.tracks) {
			for (const g of t.genres) set.add(this.normalizeGenreLabel(g));
		}
		return Array.from(set).sort();
	});

	allYears = $derived.by(() => {
		const set = new Set<number>();
		for (const m of this.movies) {
			if (m.release_year) set.add(m.release_year);
		}
		for (const s of this.series) {
			if (s.first_aired_year) set.add(s.first_aired_year);
		}
		for (const t of this.tracks) {
			if (t.release_year) set.add(t.release_year);
		}
		return Array.from(set).sort((a, b) => b - a);
	});

	allResolutions = $derived.by(() => {
		const set = new Set<string>();
		for (const m of this.movies) {
			for (const v of m.versions) {
				const r = this.normalizeResolutionLabel(v.resolution);
				if (r) set.add(r);
			}
		}
		for (const s of this.series) {
			for (const sec of s.seasons) {
				for (const ep of sec.episodes) {
					for (const v of ep.versions) {
						const r = this.normalizeResolutionLabel(v.resolution);
						if (r) set.add(r);
					}
				}
			}
		}
		return Array.from(set).sort();
	});

	allCodecs = $derived.by(() => {
		const set = new Set<string>();
		for (const m of this.movies) {
			for (const v of m.versions) {
				if (v.video_codec) set.add(v.video_codec.toLowerCase());
			}
		}
		for (const s of this.series) {
			for (const sec of s.seasons) {
				for (const ep of sec.episodes) {
					for (const v of ep.versions) {
						if (v.video_codec) set.add(v.video_codec.toLowerCase());
					}
				}
			}
		}
		return Array.from(set).sort();
	});

	allTagNames = $derived.by(() => {
		const set = new Set<string>(this.availableTags.map((t) => t.tag));
		for (const tags of Object.values(this.itemTagsMap)) {
			for (const t of tags) set.add(t);
		}
		return Array.from(set).sort();
	});

	resolvePosterUrl(kind: 'movie' | 'series', id: string, posterPath?: string | null, fallbackId?: string): string {
		if (posterPath && (posterPath.startsWith('http://') || posterPath.startsWith('https://') || posterPath.startsWith('/'))) {
			return posterPath;
		}
		if (posterPath) {
			return mediaApi.getArtworkUrl(id, 'poster');
		}
		return mediaApi.getThumbnailUrl(fallbackId ?? id);
	}

	resolveBackdropUrl(kind: 'movie' | 'series', id: string, backdropPath?: string | null, posterPath?: string | null, fallbackId?: string): string {
		if (backdropPath && (backdropPath.startsWith('http://') || backdropPath.startsWith('https://') || backdropPath.startsWith('/'))) {
			return backdropPath;
		}
		if (backdropPath) {
			return mediaApi.getArtworkUrl(id, 'backdrop');
		}
		if (posterPath) {
			return this.resolvePosterUrl(kind, id, posterPath, fallbackId);
		}
		return mediaApi.getThumbnailUrl(fallbackId ?? id);
	}

	featuredItem = $derived.by(() => {
		if (this.movies.length > 0) {
			return this.movies[0];
		}
		return null;
	});

	/**
	 * Unified Spotlight hero metadata supporting both Movies and TV Series fallback.
	 */
	spotlightHero = $derived.by<SpotlightItem | null>(() => {
		if (this.filteredMovies.length > 0) {
			const m = this.filteredMovies[0];
			return {
				kind: 'movie',
				id: m.id,
				playMediaId: m.id,
				playVersionId: m.versions[0]?.version_id,
				title: m.title,
				subtitle: m.release_year ? `${m.release_year}` : 'Feature Film',
				tagline: m.tagline,
				overview: m.overview,
				year: m.release_year,
				durationSecs: m.duration_secs,
				resolutionBadge: this.getResolutionBadge(m.versions),
				contentRating: m.content_rating,
				communityRating: m.community_rating,
				genres: m.genres,
				artworkUrl: this.resolveBackdropUrl('movie', m.id, m.backdrop_path, m.poster_path),
				movie: m
			};
		}
		if (this.filteredSeries.length > 0) {
			const s = this.filteredSeries[0];
			const firstEp = s.seasons?.[0]?.episodes?.[0];
			const totalEps = (s.seasons ?? []).reduce((n, sea) => n + (sea.episodes?.length ?? 0), 0);
			return {
				kind: 'series',
				id: s.id,
				playMediaId: firstEp?.id ?? s.id,
				playVersionId: firstEp?.versions?.[0]?.version_id,
				title: s.title,
				subtitle: `${s.seasons.length} Season${s.seasons.length !== 1 ? 's' : ''} • ${totalEps} Episodes`,
				tagline: s.network ? `On ${s.network}` : null,
				overview: s.overview || firstEp?.overview || `${totalEps} episodes indexed across ${s.seasons.length} season(s).`,
				year: s.first_aired_year,
				durationSecs: firstEp?.duration_secs ?? 0,
				resolutionBadge: firstEp ? this.getResolutionBadge(firstEp.versions) : '',
				contentRating: s.content_rating,
				communityRating: s.community_rating,
				genres: s.genres,
				artworkUrl: this.resolveBackdropUrl('series', s.id, s.backdrop_path, s.poster_path, firstEp?.id),
				series: s
			};
		}
		return null;
	});

	/**
	 * Recently added showcase merging Movies and Series ordered by newest timestamp.
	 */
	recentlyAdded = $derived.by<CatalogCollectionEntry[]>(() => {
		const entries: CatalogCollectionEntry[] = [];

		for (const m of this.filteredMovies) {
			const ts = Date.parse(m.created_at || m.updated_at || '') || 0;
			entries.push({
				kind: 'movie',
				id: m.id,
				title: m.title,
				subtitle: `${m.release_year || ''}${m.duration_secs ? ` • ${this.formatDuration(m.duration_secs)}` : ''}`.replace(/^ • /, ''),
				posterUrl: this.resolvePosterUrl('movie', m.id, m.poster_path),
				aspectClass: m.poster_path ? 'aspect-[2/3]' : 'aspect-video',
				resolutionBadge: this.getResolutionBadge(m.versions),
				communityRating: m.community_rating,
				progressRatio: this.getProgressRatio(m.id),
				isCompleted: this.isCompleted(m.id),
				timestampScore: ts,
				movie: m
			});
		}

		for (const s of this.filteredSeries) {
			const firstEp = s.seasons?.[0]?.episodes?.[0];
			const epCount = (s.seasons ?? []).reduce((n, sea) => n + (sea.episodes?.length ?? 0), 0);
			entries.push({
				kind: 'series',
				id: s.id,
				title: s.title,
				subtitle: `${s.first_aired_year ? `${s.first_aired_year} • ` : ''}${s.seasons.length}S · ${epCount} Ep`,
				posterUrl: this.resolvePosterUrl('series', s.id, s.poster_path, firstEp?.id),
				aspectClass: s.poster_path ? 'aspect-[2/3]' : 'aspect-video',
				resolutionBadge: firstEp ? this.getResolutionBadge(firstEp.versions) : '',
				communityRating: s.community_rating,
				progressRatio: 0,
				isCompleted: false,
				timestampScore: 0,
				series: s
			});
		}

		return entries.sort((a, b) => b.timestampScore - a.timestampScore).slice(0, 16);
	});

	/**
	 * Resolved profile favorites across Movies and TV Series.
	 */
	favoriteItems = $derived.by<CatalogCollectionEntry[]>(() => {
		const favIds = new Set(this.favorites.map((f) => f.media_id));
		if (favIds.size === 0) return [];
		return this.recentlyAdded.filter((item) => favIds.has(item.id));
	});

	/**
	 * Checks whether a media item ID is favorited by the active profile.
	 */
	isFavorite(mediaId: string): boolean {
		return this.favorites.some((f) => f.media_id === mediaId);
	}

	/**
	 * Toggles favorite state with optimistic UI update backed by persisted favorites API.
	 */
	async toggleFavorite(mediaId: string): Promise<boolean> {
		const currentlyFav = this.isFavorite(mediaId);
		const prev = this.favorites;

		if (currentlyFav) {
			this.favorites = prev.filter((f) => f.media_id !== mediaId);
			try {
				await mediaApi.removeFavorite(mediaId);
				toast.info('Removed from Favorites', 'Updated your personal library list');
				return false;
			} catch (err: unknown) {
				this.favorites = prev;
				const msg = err instanceof Error ? err.message : String(err);
				toast.error('Failed to remove favorite: ' + msg);
				return true;
			}
		} else {
			this.favorites = [{ media_id: mediaId, added_at: new Date().toISOString() }, ...prev];
			try {
				const res = await mediaApi.addFavorite(mediaId);
				this.favorites = [
					{ media_id: mediaId, added_at: res.added_at ?? new Date().toISOString() },
					...prev.filter((f) => f.media_id !== mediaId)
				];
				toast.success('Added to Favorites', 'Saved to your personal My List');
				void this.loadRecommendations();
				return true;
			} catch (err: unknown) {
				this.favorites = prev;
				const msg = err instanceof Error ? err.message : String(err);
				toast.error('Failed to add favorite: ' + msg);
				return false;
			}
		}
	}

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
		let res = (bestVersion.resolution || '').trim();
		const resMatch = res.match(/^(?:Res|Sd|Hd|Fhd)(\d+p)$/i);
		if (resMatch) res = resMatch[1];
		else if (/^Uhd4k$/i.test(res)) res = '4K';
		const hdr = bestVersion.hdr && bestVersion.hdr !== 'Sdr' && bestVersion.hdr !== 'None' ? ` ${bestVersion.hdr}` : '';
		return `${res}${hdr}`.trim();
	}

	/**
	 * Extracts concise technical & edition differentiator line (e.g. "HEVC · 3.0 Mbps · Extended Cut · DS4K")
	 * so duplicate or similarly-named video files can be told apart immediately on cards & lists.
	 */
	getVersionMetaLine(versions: MediaVersion[], fallbackFilePath = ''): string {
		const v = versions?.[0];
		const parts: string[] = [];
		const fp = v?.file_id || fallbackFilePath || '';
		const fileName = fp.split(/[\\/]/).pop() || '';
		if (v) {
			if (v.width > 0 && v.height > 0) {
				parts.push(`${v.width}x${v.height}`);
			}
			if (v.video_codec) {
				parts.push(v.video_codec.toUpperCase());
			}
			if (v.bitrate_kbps > 0) {
				parts.push(`${(v.bitrate_kbps / 1000).toFixed(1)} Mbps`);
			}
			const audCount = v.audio_streams?.length ?? 0;
			if (audCount > 1) {
				parts.push(`${audCount} Audio`);
			} else if (audCount === 1 && v.audio_streams[0]?.language) {
				parts.push(v.audio_streams[0].language.toUpperCase());
			}
		}
		if (fileName) {
			const tags: string[] = [];
			if (/extended/i.test(fileName)) tags.push('Extended');
			if (/director'?s?\s*cut/i.test(fileName)) tags.push('DirCut');
			if (/unrated/i.test(fileName)) tags.push('Unrated');
			if (/ds4k/i.test(fileName)) tags.push('DS4K');
			if (/10[\s._-]*bit/i.test(fileName)) tags.push('10-bit');
			if (/atmos/i.test(fileName)) tags.push('Atmos');
			if (/remux/i.test(fileName)) tags.push('Remux');
			if (tags.length > 0) parts.push(tags.slice(0, 3).join(' '));
		}
		return parts.join(' • ');
	}

	/**
	 * Extracts the clean source filename basename for disambiguating duplicate videos.
	 */
	getFileBasename(filePath?: string | null): string {
		if (!filePath) return '';
		return filePath.split(/[\\/]/).pop() || filePath;
	}

	/**
	 * Loads primary dashboard datasets (Continue Watching, Next Up, Movies, Series).
	 */
	async loadDashboard(): Promise<void> {
		this.isLoading = true;
		try {
			const [
				movies,
				series,
				tracks,
				photos,
				photoTimeline,
				photoMap,
				photoAlbums,
				continueWatching,
				nextUp,
				history,
				favorites,
				tagSnap,
				collections,
				playlists,
				recommendations
			] = await Promise.all([
				mediaApi.listMovies().catch(() => []),
				mediaApi.listSeries().catch(() => []),
				mediaApi.listTracks().catch(() => []),
				mediaApi.listPhotos().catch(() => []),
				mediaApi.getPhotoTimeline().catch(() => null),
				mediaApi.getPhotoMap().catch(() => ({ total_geotagged: 0, pins: [] })),
				mediaApi.listPhotoAlbums().catch(() => []),
				mediaApi.getContinueWatching().catch(() => []),
				mediaApi.getNextUp().catch(() => []),
				mediaApi.getWatchHistory().catch(() => []),
				mediaApi.listFavorites().catch(() => []),
				mediaApi.listTagsSnapshot().catch(() => ({ tags: [], item_tags: {} })),
				mediaApi.listCollections().catch(() => []),
				mediaApi.listPlaylists().catch(() => []),
				mediaApi.getRecommendations().catch(() => null)
			]);

			this.movies = movies;
			this.series = series;
			this.tracks = tracks;
			this.photos = photos;
			this.photoTimeline = photoTimeline;
			this.photoMapPins = photoMap?.pins ?? [];
			this.photoAlbums = Array.isArray(photoAlbums) ? photoAlbums : [];
			this.continueWatching = (Array.isArray(continueWatching) ? continueWatching : []).filter(
				(w) => w.media_id && !w.media_id.startsWith('sess_')
			);
			this.nextUp = nextUp;
			this.watchHistory = (Array.isArray(history) ? history : []).filter(
				(w) => w.media_id && !w.media_id.startsWith('sess_')
			);
			this.favorites = Array.isArray(favorites) ? favorites : [];
			this.availableTags = Array.isArray(tagSnap.tags) ? tagSnap.tags : [];
			this.itemTagsMap = tagSnap.item_tags ?? {};
			this.collections = Array.isArray(collections) ? collections : [];
			this.playlists = Array.isArray(playlists) ? playlists : [];
			this.recommendations = recommendations;

			// Default to Home when video/series exist; fallback to music/photos if video library is empty
			if (this.activeDomain === 'all' && movies.length === 0 && series.length === 0) {
				if (tracks.length > 0) this.activeDomain = 'music';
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
			const [photos, timeline, mapRes] = await Promise.all([
				mediaApi.listPhotos(),
				mediaApi.getPhotoTimeline().catch(() => null),
				mediaApi.getPhotoMap().catch(() => ({ total_geotagged: 0, pins: [] }))
			]);
			this.photos = photos;
			this.photoTimeline = timeline;
			this.photoMapPins = mapRes.pins ?? [];
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to load photos: ' + msg);
		}
	}

	async loadPhotoViews(): Promise<void> {
		const [timeline, mapRes, albums] = await Promise.all([
			mediaApi.getPhotoTimeline().catch(() => null),
			mediaApi.getPhotoMap().catch(() => ({ total_geotagged: 0, pins: [] })),
			mediaApi.listPhotoAlbums().catch(() => this.photoAlbums)
		]);
		if (timeline) {
			this.photoTimeline = timeline;
			this.photos = timeline.photos;
		}
		this.photoMapPins = mapRes.pins ?? [];
		this.photoAlbums = Array.isArray(albums) ? albums : this.photoAlbums;
	}

	async loadPhotoAlbums(): Promise<void> {
		try {
			this.photoAlbums = await mediaApi.listPhotoAlbums();
		} catch {
			// Ignore album background fetch failures
		}
	}

	async createPhotoAlbum(name: string, description = '', photoIds: string[] = []): Promise<PhotoAlbum | null> {
		try {
			const created = await mediaApi.createPhotoAlbum(name, description, photoIds);
			this.photoAlbums = [created, ...this.photoAlbums];
			toast.success(`Album "${created.name}" created`);
			return created;
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to create album: ' + msg);
			return null;
		}
	}

	async deletePhotoAlbum(albumId: string): Promise<void> {
		try {
			await mediaApi.deletePhotoAlbum(albumId);
			this.photoAlbums = this.photoAlbums.filter((a) => a.id !== albumId);
			if (this.activeAlbumId === albumId) this.activeAlbumId = null;
			toast.info('Photo album deleted');
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to delete album: ' + msg);
		}
	}

	async addPhotosToAlbum(albumId: string, photoIds: string[]): Promise<PhotoAlbum | null> {
		try {
			const updated = await mediaApi.addPhotosToAlbum(albumId, photoIds);
			this.photoAlbums = this.photoAlbums.map((a) => (a.id === albumId ? updated : a));
			toast.success(`Added ${photoIds.length} photo(s) to "${updated.name}"`);
			return updated;
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to add photos to album: ' + msg);
			return null;
		}
	}

	async removePhotoFromAlbum(albumId: string, photoId: string): Promise<void> {
		try {
			const updated = await mediaApi.removePhotoFromAlbum(albumId, photoId);
			this.photoAlbums = this.photoAlbums.map((a) => (a.id === albumId ? updated : a));
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to remove photo from album: ' + msg);
		}
	}

	togglePhotoSelectMode(): void {
		this.photoSelectMode = !this.photoSelectMode;
		if (!this.photoSelectMode) {
			this.selectedPhotoIds = [];
		}
	}

	togglePhotoSelection(photoId: string): void {
		if (!this.photoSelectMode) this.photoSelectMode = true;
		if (this.selectedPhotoIds.includes(photoId)) {
			this.selectedPhotoIds = this.selectedPhotoIds.filter((id) => id !== photoId);
		} else {
			this.selectedPhotoIds = [...this.selectedPhotoIds, photoId];
		}
	}

	selectAllVisiblePhotos(): void {
		this.photoSelectMode = true;
		this.selectedPhotoIds = this.filteredPhotos.map((p) => p.id);
	}

	clearPhotoSelection(): void {
		this.selectedPhotoIds = [];
		this.photoSelectMode = false;
	}

	async downloadPhotoBatchZip(photoIds: string[], archiveName = 'umh-photos-export'): Promise<Blob | null> {
		if (photoIds.length === 0) return null;
		try {
			const blob = await mediaApi.downloadPhotosZip(photoIds, archiveName);
			if (typeof URL !== 'undefined' && typeof document !== 'undefined' && typeof URL.createObjectURL === 'function') {
				const url = URL.createObjectURL(blob);
				const a = document.createElement('a');
				a.href = url;
				a.download = `${archiveName}.zip`;
				document.body.appendChild(a);
				a.click();
				a.remove();
				setTimeout(() => URL.revokeObjectURL(url), 1000);
			}
			toast.success(`Exported ${photoIds.length} photo(s) as ZIP`);
			return blob;
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Batch ZIP download failed: ' + msg);
			return null;
		}
	}

	async batchTagSelectedPhotos(rawTag: string): Promise<boolean> {
		const clean = rawTag.trim().toLowerCase();
		if (!clean || this.selectedPhotoIds.length === 0) return false;
		try {
			const res = await mediaApi.batchTagPhotos(this.selectedPhotoIds, clean);
			for (const pid of this.selectedPhotoIds) {
				const prev = this.itemTagsMap[pid] ?? [];
				if (!prev.includes(clean)) {
					this.itemTagsMap = { ...this.itemTagsMap, [pid]: [...prev, clean].sort() };
				}
			}
			await this.loadTags();
			toast.success(`Tagged ${res.tagged_count} photo(s) with "${res.tag}"`);
			return true;
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Batch tagging failed: ' + msg);
			return false;
		}
	}

	async batchDeleteSelectedPhotos(): Promise<boolean> {
		if (this.selectedPhotoIds.length === 0) return false;
		try {
			const res = await mediaApi.batchDeletePhotos(this.selectedPhotoIds);
			const deletedSet = new Set(res.deleted_ids);
			this.photos = this.photos.filter((p) => !deletedSet.has(p.id));
			this.photoMapPins = this.photoMapPins.filter((pin) => !deletedSet.has(pin.id));
			this.selectedPhotoIds = [];
			this.photoSelectMode = false;
			await this.loadPhotoAlbums();
			toast.info(`Deleted ${res.deleted_count} photo(s)`);
			return true;
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Batch delete blocked: ' + msg);
			return false;
		}
	}

	openSlideshow(photos: Photo[], startIndex = 0): void {
		if (photos.length === 0) return;
		this.slideshowPhotos = photos;
		this.slideshowStartIndex = Math.max(0, Math.min(startIndex, photos.length - 1));
		this.isSlideshowOpen = true;
	}

	closeSlideshow(): void {
		this.isSlideshowOpen = false;
	}

	openPhotoEditor(photo: Photo): void {
		this.selectedPhoto = null;
		this.editingPhoto = photo;
	}

	closePhotoEditor(): void {
		this.editingPhoto = null;
	}

	async loadAiWorkspace(): Promise<void> {
		const [status, peopleRes] = await Promise.all([
			mediaApi.getAiStatus().catch(() => null),
			mediaApi.listPeopleClusters().catch(() => ({ enabled: false, people: [] }))
		]);
		if (status) this.aiStatus = status;
		this.aiPeople = peopleRes.people ?? [];
	}

	async triggerAiIndex(force = false, sync = true): Promise<void> {
		this.isAiIndexing = true;
		try {
			await mediaApi.triggerAiIndex(force, sync);
			await this.loadAiWorkspace();
			toast.success('Local AI Indexing Complete', 'Scene tags & face clusters updated locally');
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('AI Indexing unavailable: ' + msg);
		} finally {
			this.isAiIndexing = false;
		}
	}

	async runAiSemanticSearch(query: string): Promise<void> {
		this.aiSearchQuery = query;
		const clean = query.trim();
		if (!clean) {
			this.aiSearchHits = [];
			return;
		}
		try {
			const res = await mediaApi.aiSemanticSearch(clean, 25);
			this.aiSearchHits = res.hits ?? [];
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Smart search error: ' + msg);
		}
	}

	async openPersonCluster(personId: string | null): Promise<void> {
		this.selectedPersonId = personId;
		if (!personId) {
			this.selectedPersonPhotos = [];
			return;
		}
		try {
			const res = await mediaApi.getPersonPhotos(personId);
			this.selectedPersonPhotos = res.photos ?? [];
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to load person photos: ' + msg);
		}
	}

	async renamePersonCluster(personId: string, name: string): Promise<void> {
		const clean = name.trim();
		if (!clean) return;
		try {
			await mediaApi.renamePersonCluster(personId, clean);
			this.aiPeople = this.aiPeople.map((p) => (p.person_id === personId ? { ...p, name: clean } : p));
			toast.success(`Named person "${clean}"`);
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to rename person: ' + msg);
		}
	}

	async mergePeopleClusters(sourceId: string, targetId: string): Promise<void> {
		if (!sourceId || !targetId || sourceId === targetId) return;
		try {
			await mediaApi.mergePeopleClusters(sourceId, targetId);
			await this.loadAiWorkspace();
			toast.success('Merged face clusters');
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to merge clusters: ' + msg);
		}
	}

	openPhotoOnMap(photoId: string): void {
		this.selectedPhoto = null;
		this.activeDomain = 'photos';
		this.photoViewMode = 'map';
		this.focusedMapPhotoId = photoId;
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
	clearFilters(): void {
		this.searchQuery = '';
		this.selectedGenre = '';
		this.selectedYear = '';
		this.selectedResolution = '';
		this.selectedCodec = '';
		this.selectedTag = '';
		this.searchElapsedMs = null;
		this.searchEngine = '';
	}

	async runUnifiedSearch(): Promise<UnifiedSearchResponse | null> {
		if (!this.hasActiveFilters) {
			this.searchElapsedMs = null;
			this.searchEngine = '';
			return null;
		}
		try {
			const res = await mediaApi.unifiedSearch({
				q: this.searchQuery.trim() || undefined,
				domain: this.activeDomain !== 'all' && this.activeDomain !== 'episodes' ? this.activeDomain : undefined,
				genre: this.selectedGenre || undefined,
				year: this.selectedYear ? Number(this.selectedYear) : undefined,
				resolution: this.selectedResolution || undefined,
				tag: this.selectedTag || undefined,
				codec: this.selectedCodec || undefined
			});
			this.searchElapsedMs = typeof res.elapsed_ms === 'number' ? res.elapsed_ms : null;
			this.searchEngine = res.engine ?? '';
			return res;
		} catch {
			return null;
		}
	}

	async loadTags(): Promise<void> {
		try {
			const snap = await mediaApi.listTagsSnapshot();
			this.availableTags = snap.tags;
			this.itemTagsMap = snap.item_tags;
		} catch {
			// Ignore background tag fetch failure when offline/unauthenticated
		}
	}

	async loadItemTags(mediaId: string): Promise<string[]> {
		try {
			const tags = await mediaApi.getItemTags(mediaId);
			this.itemTagsMap = { ...this.itemTagsMap, [mediaId]: tags };
			return tags;
		} catch {
			return this.itemTagsMap[mediaId] ?? [];
		}
	}

	async addTag(mediaId: string, rawTag: string): Promise<string[]> {
		const clean = rawTag.trim().toLowerCase();
		if (!clean) return this.itemTagsMap[mediaId] ?? [];
		try {
			const tags = await mediaApi.addItemTag(mediaId, clean);
			this.itemTagsMap = { ...this.itemTagsMap, [mediaId]: tags };
			await this.loadTags();
			toast.success(`Tagged "${clean}"`, 'Saved to your search index');
			return tags;
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to add tag: ' + msg);
			return this.itemTagsMap[mediaId] ?? [];
		}
	}

	async removeTag(mediaId: string, tag: string): Promise<string[]> {
		try {
			const tags = await mediaApi.removeItemTag(mediaId, tag);
			this.itemTagsMap = { ...this.itemTagsMap, [mediaId]: tags };
			await this.loadTags();
			return tags;
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to remove tag: ' + msg);
			return this.itemTagsMap[mediaId] ?? [];
		}
	}

	async enrichMetadata(mediaId: string): Promise<void> {
		try {
			const res = await mediaApi.enrichItem(mediaId);
			if (res.offline_only) {
				toast.info('Offline Mode', res.message || 'Set UMH_TMDB_API_KEY to enable optional TMDb enrichment.');
			} else if (res.enriched) {
				toast.success('Metadata Enriched', 'Artwork & details cached locally');
				await this.loadDashboard();
			} else {
				toast.info('No Updates', 'Local NFO/metadata is already up to date');
			}
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Enrichment failed: ' + msg);
		}
	}

	selectMovie(movie: Movie | null): void {
		this.selectedMovie = movie;
		if (movie) void this.loadItemTags(movie.id);
	}

	selectSeries(series: Series | null): void {
		this.selectedSeries = series;
		if (series) void this.loadItemTags(series.id);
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
		this.continueWatching = (Array.isArray(continueWatching) ? continueWatching : []).filter(
			(w) => w.media_id && !w.media_id.startsWith('sess_')
		);
		this.nextUp = nextUp;
		this.watchHistory = (Array.isArray(history) ? history : []).filter(
			(w) => w.media_id && !w.media_id.startsWith('sess_')
		);
		void this.loadRecommendations();
	}

	async loadRecommendations(): Promise<void> {
		try {
			this.recommendations = await mediaApi.getRecommendations();
		} catch {
			// Ignore background recommendation failures
		}
	}

	async loadCollectionsAndPlaylists(): Promise<void> {
		const [cols, pls] = await Promise.all([
			mediaApi.listCollections().catch(() => this.collections),
			mediaApi.listPlaylists().catch(() => this.playlists)
		]);
		this.collections = Array.isArray(cols) ? cols : this.collections;
		this.playlists = Array.isArray(pls) ? pls : this.playlists;
	}

	openAddToListModal(mediaId: string, kind: string, title: string): void {
		this.addToListTarget = { mediaId, kind, title };
		this.isAddToListModalOpen = true;
		void this.loadCollectionsAndPlaylists();
	}

	closeAddToListModal(): void {
		this.isAddToListModalOpen = false;
		this.addToListTarget = null;
	}

	async createCollection(name: string, description = ''): Promise<MediaCollection | null> {
		try {
			const created = await mediaApi.createCollection(name, description);
			this.collections = [created, ...this.collections];
			toast.success(`Collection "${created.name}" created`);
			return created;
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to create collection: ' + msg);
			return null;
		}
	}

	async deleteCollection(collectionId: string): Promise<void> {
		try {
			await mediaApi.deleteCollection(collectionId);
			this.collections = this.collections.filter((c) => c.id !== collectionId);
			toast.info('Collection removed');
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to delete collection: ' + msg);
		}
	}

	async addToCollection(collectionId: string, mediaId: string, mediaKind = 'movie'): Promise<void> {
		try {
			const updated = await mediaApi.addToCollection(collectionId, mediaId, mediaKind);
			this.collections = this.collections.map((c) => (c.id === collectionId ? updated : c));
			toast.success(`Added to ${updated.name}`);
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to add to collection: ' + msg);
		}
	}

	async removeFromCollection(collectionId: string, mediaId: string): Promise<void> {
		try {
			const updated = await mediaApi.removeFromCollection(collectionId, mediaId);
			this.collections = this.collections.map((c) => (c.id === collectionId ? updated : c));
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to remove from collection: ' + msg);
		}
	}

	async createPlaylist(
		name: string,
		description = '',
		domain: 'video' | 'music' | 'mixed' = 'mixed'
	): Promise<MediaPlaylist | null> {
		try {
			const created = await mediaApi.createPlaylist(name, description, domain);
			this.playlists = [created, ...this.playlists];
			toast.success(`Playlist "${created.name}" created`);
			return created;
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to create playlist: ' + msg);
			return null;
		}
	}

	async deletePlaylist(playlistId: string): Promise<void> {
		try {
			await mediaApi.deletePlaylist(playlistId);
			this.playlists = this.playlists.filter((p) => p.id !== playlistId);
			toast.info('Playlist deleted');
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to delete playlist: ' + msg);
		}
	}

	async addToPlaylist(playlistId: string, mediaId: string, mediaKind = 'movie'): Promise<void> {
		try {
			const updated = await mediaApi.addToPlaylist(playlistId, mediaId, mediaKind);
			this.playlists = this.playlists.map((p) => (p.id === playlistId ? updated : p));
			toast.success(`Queued on ${updated.name}`);
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to add to playlist: ' + msg);
		}
	}

	async removeFromPlaylist(playlistId: string, itemId: string): Promise<void> {
		try {
			const updated = await mediaApi.removeFromPlaylist(playlistId, itemId);
			this.playlists = this.playlists.map((p) => (p.id === playlistId ? updated : p));
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to remove playlist entry: ' + msg);
		}
	}

	async movePlaylistItem(playlistId: string, fromIdx: number, toIdx: number): Promise<void> {
		const pl = this.playlists.find((p) => p.id === playlistId);
		if (!pl) return;
		if (fromIdx < 0 || toIdx < 0 || fromIdx >= pl.items.length || toIdx >= pl.items.length || fromIdx === toIdx) {
			return;
		}
		const reordered = [...pl.items];
		const [moved] = reordered.splice(fromIdx, 1);
		reordered.splice(toIdx, 0, moved);
		const orderedIds = reordered.map((i) => i.item_id);
		this.playlists = this.playlists.map((p) => (p.id === playlistId ? { ...p, items: reordered } : p));
		try {
			const updated = await mediaApi.reorderPlaylist(playlistId, orderedIds);
			this.playlists = this.playlists.map((p) => (p.id === playlistId ? updated : p));
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to reorder playlist: ' + msg);
			await this.loadCollectionsAndPlaylists();
		}
	}

	async cleanupPlaylist(playlistId: string): Promise<void> {
		try {
			const res = await mediaApi.cleanupPlaylist(playlistId);
			this.playlists = this.playlists.map((p) => (p.id === playlistId ? res.playlist : p));
			toast.info('Playlist Cleaned', `Removed ${res.removed_count} unavailable item(s)`);
		} catch (err: unknown) {
			const msg = err instanceof Error ? err.message : String(err);
			toast.error('Failed to clean playlist: ' + msg);
		}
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
