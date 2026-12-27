<script lang="ts">
	import { onMount } from 'svelte';
	import { auth } from '../../stores/auth.svelte';
	import { mediaStore } from '../../stores/media.svelte';
	import { mediaApi } from '../../api/media';
	import PosterCard from './PosterCard.svelte';
	import MediaScannerModal from './MediaScannerModal.svelte';
	import MediaCarouselRow from './MediaCarouselRow.svelte';
	import MediaDetailsModal from './MediaDetailsModal.svelte';
	import PhotoTimeline from './PhotoTimeline.svelte';
	import PhotoMapView from './PhotoMapView.svelte';
	import PhotoSlideshowModal from './PhotoSlideshowModal.svelte';
	import PhotoEditorModal from './PhotoEditorModal.svelte';
	import PhotoPeopleAiView from './PhotoPeopleAiView.svelte';
	import { playerStore } from '../../stores/player.svelte';
	import { audioStore } from '../../stores/audio.svelte';
	import { castStore } from '../../stores/casting.svelte';
	import { storage as storageStore } from '../../stores/storage.svelte';
	import { isPathOnReadOnlyRoot } from '../../utils/photoTimelineLayout';
	import { toast } from '../../stores/toast.svelte';
	import type { MediaPlaylist } from '../../types/media';
	import Button from '../Button.svelte';
	import Badge from '../Badge.svelte';

	interface Props {
		onPlayMedia?: (mediaId: string, versionId?: string, title?: string, subtitle?: string) => void;
	}

	let { onPlayMedia }: Props = $props();

	let lastAuthLoaded = false;
	let isRefreshingLibrary = $state(false);
	let showFilters = $state(false);
	let newPlaylistTitle = $state('');

	async function handleRefreshLibrary() {
		if (isRefreshingLibrary) return;
		isRefreshingLibrary = true;
		try {
			await Promise.all([mediaStore.loadDashboard(), storageStore.refresh()]);
			toast.success('Library Refreshed', 'Checked enrolled storage roots for updated catalog items.');
		} catch (e) {
			toast.error('Refresh Failed', e instanceof Error ? e.message : 'Could not refresh library.');
		} finally {
			isRefreshingLibrary = false;
		}
	}
	let newCollectionTitle = $state('');
	let newAlbumName = $state('');
	let newAlbumDesc = $state('');
	let batchTagInput = $state('');
	let batchTargetAlbumId = $state('');

	const activePhotoAlbum = $derived(
		mediaStore.activeAlbumId
			? mediaStore.photoAlbums.find((a) => a.id === mediaStore.activeAlbumId) ?? null
			: null
	);

	const selectedPhotosList = $derived.by(() => {
		const idSet = new Set(mediaStore.selectedPhotoIds);
		return mediaStore.photos.filter((p) => idSet.has(p.id));
	});

	const hasReadOnlyInSelection = $derived(
		selectedPhotosList.some((p) => isPathOnReadOnlyRoot(p.file_id, storageStore.roots))
	);

	function startPlaylistPlayback(pl: MediaPlaylist, startIdx = 0) {
		const playable = pl.items
			.filter((i) => i.available)
			.map((i) => ({
				mediaId: i.media_id,
				versionId: i.version_id ?? undefined,
				title: i.title,
				subtitle: i.subtitle,
				durationSecs: i.duration_secs
			}));
		if (playable.length === 0) return;
		const safeIdx = Math.max(0, Math.min(startIdx, playable.length - 1));
		void playerStore.startPlaylistQueue(pl.id, pl.name, playable, safeIdx);
	}

	onMount(() => {
		if (auth.isAuthenticated) {
			lastAuthLoaded = true;
			void mediaStore.loadDashboard();
			if (storageStore.roots.length === 0) void storageStore.refresh();
		}
	});

	$effect(() => {
		if (auth.isAuthenticated && !lastAuthLoaded) {
			lastAuthLoaded = true;
			void mediaStore.loadDashboard();
			if (storageStore.roots.length === 0) void storageStore.refresh();
		} else if (!auth.isAuthenticated) {
			lastAuthLoaded = false;
		}
	});

	function resolveMediaMetadata(mediaId: string): {
		title: string;
		subtitle: string;
		versionId?: string;
	} {
		const movie = mediaStore.movies.find((m) => m.id === mediaId);
		if (movie) {
			return {
				title: movie.title,
				subtitle: movie.release_year ? `${movie.release_year}` : 'Movie',
				versionId: movie.versions[0]?.version_id
			};
		}
		for (const series of mediaStore.series) {
			for (const season of series.seasons) {
				const ep = season.episodes.find((e) => e.id === mediaId);
				if (ep) {
					return {
						title: `${series.title} — ${ep.title}`,
						subtitle: `Season ${ep.season_number} • Episode ${ep.episode_number}`,
						versionId: ep.versions[0]?.version_id
					};
				}
			}
		}
		return { title: mediaId, subtitle: '' };
	}

	function handlePlay(mediaId: string, versionId?: string, title?: string, subtitle?: string) {
		if (!onPlayMedia) return;
		const resolved = resolveMediaMetadata(mediaId);
		onPlayMedia(
			mediaId,
			versionId ?? resolved.versionId,
			title ?? resolved.title,
			subtitle ?? resolved.subtitle
		);
	}
</script>

<div class="space-y-6 animate-fade-in pb-12">
	<!-- Top Bar: Domains, Filters, and Actions -->
	<div class="flex flex-col 2xl:flex-row 2xl:items-center justify-between gap-3 bg-surface/95 border border-edge rounded-2xl p-3 sm:p-4">
		<!-- Domain Navigation Tabs (single-row crisp pills, zero 2-line wrapping) -->
		<div class="flex items-center gap-1.5 overflow-x-auto no-scrollbar shrink-0" role="tablist">
			<button
				type="button"
				role="tab"
				aria-selected={mediaStore.activeDomain === 'all'}
				class="px-3.5 py-2 rounded-xl text-xs font-semibold transition-colors whitespace-nowrap shrink-0 {mediaStore.activeDomain === 'all' ? 'bg-accent text-accent-ink shadow-sm' : 'text-ink-muted hover:text-ink hover:bg-surface-elevated'}"
				onclick={() => { mediaStore.activeDomain = 'all'; }}
			>
				Home
			</button>
			<button
				type="button"
				role="tab"
				aria-selected={mediaStore.activeDomain === 'movies'}
				class="px-3.5 py-2 rounded-xl text-xs font-semibold transition-colors whitespace-nowrap shrink-0 {mediaStore.activeDomain === 'movies' ? 'bg-accent text-accent-ink shadow-sm' : 'text-ink-muted hover:text-ink hover:bg-surface-elevated'}"
				onclick={() => { mediaStore.activeDomain = 'movies'; }}
			>
				Movies ({mediaStore.movies.length})
			</button>
			<button
				type="button"
				role="tab"
				aria-selected={mediaStore.activeDomain === 'series'}
				class="px-3.5 py-2 rounded-xl text-xs font-semibold transition-colors whitespace-nowrap shrink-0 {mediaStore.activeDomain === 'series' ? 'bg-accent text-accent-ink shadow-sm' : 'text-ink-muted hover:text-ink hover:bg-surface-elevated'}"
				onclick={() => { mediaStore.activeDomain = 'series'; void mediaStore.loadSeries(); }}
			>
				TV Series ({mediaStore.series.length})
			</button>
			<button
				type="button"
				role="tab"
				aria-selected={mediaStore.activeDomain === 'episodes'}
				class="px-3.5 py-2 rounded-xl text-xs font-semibold transition-colors whitespace-nowrap shrink-0 {mediaStore.activeDomain === 'episodes' ? 'bg-accent text-accent-ink shadow-sm' : 'text-ink-muted hover:text-ink hover:bg-surface-elevated'}"
				onclick={() => { mediaStore.activeDomain = 'episodes'; void mediaStore.loadSeries(); }}
			>
				Episodes ({mediaStore.filteredEpisodes.length})
			</button>
			<button
				type="button"
				role="tab"
				aria-selected={mediaStore.activeDomain === 'playlists'}
				class="px-3.5 py-2 rounded-xl text-xs font-semibold transition-colors whitespace-nowrap shrink-0 {mediaStore.activeDomain === 'playlists' ? 'bg-accent text-accent-ink shadow-sm' : 'text-ink-muted hover:text-ink hover:bg-surface-elevated'}"
				onclick={() => { mediaStore.activeDomain = 'playlists'; void mediaStore.loadCollectionsAndPlaylists(); }}
			>
				Lists ({mediaStore.playlists.length + mediaStore.collections.length})
			</button>
			<button
				type="button"
				role="tab"
				aria-selected={mediaStore.activeDomain === 'music'}
				class="px-3.5 py-2 rounded-xl text-xs font-semibold transition-colors whitespace-nowrap shrink-0 {mediaStore.activeDomain === 'music' ? 'bg-accent text-accent-ink shadow-sm' : 'text-ink-muted hover:text-ink hover:bg-surface-elevated'}"
				onclick={() => { mediaStore.activeDomain = 'music'; void mediaStore.loadTracks(); }}
			>
				Music ({mediaStore.tracks.length})
			</button>
			<button
				type="button"
				role="tab"
				aria-selected={mediaStore.activeDomain === 'photos'}
				class="px-3.5 py-2 rounded-xl text-xs font-semibold transition-colors whitespace-nowrap shrink-0 {mediaStore.activeDomain === 'photos' ? 'bg-accent text-accent-ink shadow-sm' : 'text-ink-muted hover:text-ink hover:bg-surface-elevated'}"
				onclick={() => { mediaStore.activeDomain = 'photos'; void mediaStore.loadPhotos(); }}
			>
				Photos ({mediaStore.photos.length})
			</button>
		</div>

		<!-- Compact TV-Friendly Controls Row (Filters collapsible to keep posters above the fold) -->
		<div class="flex flex-wrap items-center gap-1.5 sm:gap-2 w-full 2xl:w-auto 2xl:justify-end">
			<button
				type="button"
				onclick={() => { showFilters = !showFilters; }}
				aria-expanded={showFilters}
				class="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl border text-xs font-semibold transition-colors whitespace-nowrap focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent {showFilters || mediaStore.hasActiveFilters
					? 'bg-accent text-accent-ink border-accent'
					: 'bg-surface-elevated border-edge text-ink-secondary hover:text-ink'}"
			>
				<svg class="w-3.5 h-3.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M3 4a1 1 0 011-1h16a1 1 0 011 1v2.586a1 1 0 01-.293.707l-6.414 6.414a1 1 0 00-.293.707V17l-4 4v-6.586a1 1 0 00-.293-.707L3.293 7.293A1 1 0 013 6.586V4z" />
				</svg>
				<span>Filters{mediaStore.hasActiveFilters ? ' (Active)' : ''}</span>
			</button>

			<!-- Instant Refresh Trigger -->
			<Button variant="outline" size="sm" onclick={handleRefreshLibrary} disabled={isRefreshingLibrary}>
				<svg class="w-3.5 h-3.5 mr-1.5 {isRefreshingLibrary ? 'animate-spin' : ''}" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 4v5h.582m15.356 2A8.001 8.001 0 004.582 9m0 0H9m11 11v-5h-.581m0 0a8.003 8.003 0 01-15.357-2m15.357 2H15" />
				</svg>
				{isRefreshingLibrary ? 'Refreshing...' : 'Refresh'}
			</Button>

			<!-- Scan Trigger -->
			<Button variant="secondary" size="sm" onclick={() => mediaStore.openScannerModal()}>
				<svg class="w-3.5 h-3.5 mr-1.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z" />
				</svg>
				Scan
			</Button>
		</div>
	</div>

	<!-- Collapsible Advanced Filter Bar (Hidden by default for clean Netflix/Prime TV layout) -->
	{#if showFilters || mediaStore.hasActiveFilters}
		<div class="flex flex-wrap items-center gap-1.5 sm:gap-2 p-2.5 rounded-2xl bg-surface/80 border border-edge animate-fade-in">
			<!-- Unified Ctrl+K Search Pill Trigger -->
			<button
				type="button"
				onclick={() => {
					if (typeof window !== 'undefined') {
						window.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', ctrlKey: true, bubbles: true }));
					}
				}}
				aria-label="Search library via unified Ctrl+K bar"
				data-testid="media-ctrl-k-pill"
				class="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-xl border border-edge bg-surface-elevated hover:border-edge-strong text-xs font-medium text-ink-secondary hover:text-ink transition-colors whitespace-nowrap"
			>
				<svg class="w-3.5 h-3.5 text-ink-muted" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z" />
				</svg>
				<span>Search</span>
				<kbd class="px-1 py-0.5 rounded bg-surface border border-edge font-mono text-[10px] text-ink-muted">Ctrl+K</kbd>
			</button>

			{#if mediaStore.searchQuery.trim()}
				<button
					type="button"
					onclick={() => {
						mediaStore.searchQuery = '';
						void mediaStore.runUnifiedSearch();
					}}
					aria-label="Clear search query filter"
					class="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-full bg-accent/15 border border-accent/40 text-xs font-semibold text-accent hover:bg-accent/25 transition-colors whitespace-nowrap"
				>
					<span>Query: &ldquo;{mediaStore.searchQuery.trim()}&rdquo;</span>
					<span aria-hidden="true">×</span>
				</button>
			{/if}

			{#if mediaStore.activeDomain === 'all' || mediaStore.activeDomain === 'movies' || mediaStore.activeDomain === 'series' || mediaStore.activeDomain === 'episodes'}
				<button
					type="button"
					aria-pressed={mediaStore.selectedResolution === '4K UHD'}
					onclick={() => {
						mediaStore.selectedResolution = mediaStore.selectedResolution === '4K UHD' ? '' : '4K UHD';
						void mediaStore.runUnifiedSearch();
					}}
					class="px-2.5 py-1.5 rounded-full border text-xs font-semibold transition-colors whitespace-nowrap {mediaStore.selectedResolution === '4K UHD'
						? 'bg-accent text-accent-ink border-accent'
						: 'bg-surface-elevated border-edge text-ink-muted hover:text-ink'}"
				>
					4K UHD
				</button>

				<button
					type="button"
					aria-pressed={mediaStore.selectedCodec === 'hevc'}
					onclick={() => {
						mediaStore.selectedCodec = mediaStore.selectedCodec === 'hevc' ? '' : 'hevc';
						void mediaStore.runUnifiedSearch();
					}}
					class="px-2.5 py-1.5 rounded-full border text-xs font-semibold transition-colors whitespace-nowrap {mediaStore.selectedCodec === 'hevc'
						? 'bg-accent text-accent-ink border-accent'
						: 'bg-surface-elevated border-edge text-ink-muted hover:text-ink'}"
				>
					HEVC
				</button>
			{/if}

			<!-- Facet Dropdowns (Genre, Year, Resolution, Codec, Custom Tag) -->
			{#if mediaStore.activeDomain === 'all' || mediaStore.activeDomain === 'movies' || mediaStore.activeDomain === 'series' || mediaStore.activeDomain === 'episodes'}
				<select
					aria-label="Filter by genre"
					bind:value={mediaStore.selectedGenre}
					onchange={() => { void mediaStore.runUnifiedSearch(); }}
					class="px-2 py-1.5 bg-surface-elevated border border-edge rounded-xl text-xs text-ink focus:outline-none focus:border-accent"
				>
					<option class="bg-surface text-ink" value="">All Genres</option>
					{#each mediaStore.allGenres as genre}
						<option class="bg-surface text-ink" value={genre}>{genre}</option>
					{/each}
				</select>

				<select
					aria-label="Filter by year"
					bind:value={mediaStore.selectedYear}
					onchange={() => { void mediaStore.runUnifiedSearch(); }}
					class="px-2 py-1.5 bg-surface-elevated border border-edge rounded-xl text-xs text-ink focus:outline-none focus:border-accent"
				>
					<option class="bg-surface text-ink" value="">All Years</option>
					{#each mediaStore.allYears as yr}
						<option class="bg-surface text-ink" value={String(yr)}>{yr}</option>
					{/each}
				</select>

				<select
					aria-label="Filter by resolution"
					bind:value={mediaStore.selectedResolution}
					onchange={() => { void mediaStore.runUnifiedSearch(); }}
					class="px-2 py-1.5 bg-surface-elevated border border-edge rounded-xl text-xs text-ink focus:outline-none focus:border-accent"
				>
					<option class="bg-surface text-ink" value="">Any Quality</option>
					{#each mediaStore.allResolutions as res}
						<option class="bg-surface text-ink" value={res}>{res}</option>
					{/each}
				</select>

				<select
					aria-label="Filter by codec"
					bind:value={mediaStore.selectedCodec}
					onchange={() => { void mediaStore.runUnifiedSearch(); }}
					class="px-2 py-1.5 bg-surface-elevated border border-edge rounded-xl text-xs text-ink focus:outline-none focus:border-accent"
				>
					<option class="bg-surface text-ink" value="">Any Codec</option>
					{#each mediaStore.allCodecs as codec}
						<option class="bg-surface text-ink" value={codec}>{codec.toUpperCase()}</option>
					{/each}
				</select>
			{/if}

			<select
				aria-label="Filter by custom tag"
				bind:value={mediaStore.selectedTag}
				onchange={() => { void mediaStore.runUnifiedSearch(); }}
				class="px-2 py-1.5 bg-surface-elevated border border-edge rounded-xl text-xs text-ink focus:outline-none focus:border-accent"
			>
				<option class="bg-surface text-ink" value="">All Tags</option>
				{#each mediaStore.allTagNames as tag}
					<option class="bg-surface text-ink" value={tag}>#{tag}</option>
				{/each}
			</select>

			{#if mediaStore.hasActiveFilters}
				<button
					type="button"
					onclick={() => mediaStore.clearFilters()}
					class="px-2.5 py-1.5 rounded-xl border border-edge bg-surface-elevated text-xs font-medium text-ink-muted hover:text-ink transition-colors whitespace-nowrap"
				>
					Clear{#if mediaStore.searchElapsedMs !== null} · {mediaStore.searchElapsedMs.toFixed(1)}ms{/if}
				</button>
			{/if}

			<!-- Grid / List View Mode Switcher -->
			{#if mediaStore.activeDomain !== 'all' && mediaStore.activeDomain !== 'music' && mediaStore.activeDomain !== 'photos'}
				<div class="inline-flex items-center rounded-xl border border-edge bg-surface-elevated p-0.5 shrink-0" role="group" aria-label="Catalog view layout">
					<button
						type="button"
						onclick={() => { mediaStore.viewMode = 'grid'; }}
						class="px-2.5 py-1 rounded-lg text-xs font-semibold transition-colors {mediaStore.viewMode === 'grid' ? 'bg-accent text-accent-ink shadow-sm' : 'text-ink-muted hover:text-ink'}"
						aria-label="Grid view"
					>
						Grid
					</button>
					<button
						type="button"
						onclick={() => { mediaStore.viewMode = 'list'; }}
						class="px-2.5 py-1 rounded-lg text-xs font-semibold transition-colors {mediaStore.viewMode === 'list' ? 'bg-accent text-accent-ink shadow-sm' : 'text-ink-muted hover:text-ink'}"
						aria-label="Detailed list view"
					>
						List
					</button>
				</div>
			{/if}
		</div>
	{/if}

	<!-- Full-Bleed Cinematic Hero Spotlight (Shown on Home & Movies when not filtering) -->
	{#if (mediaStore.activeDomain === 'all' || mediaStore.activeDomain === 'movies') && !mediaStore.hasActiveFilters && mediaStore.spotlightHero}
		{@const hero = mediaStore.spotlightHero}
		{@const heroProg = mediaStore.getProgressRatio(hero.playMediaId)}
		{@const heroCompleted = mediaStore.isCompleted(hero.playMediaId)}
		{@const heroFav = mediaStore.isFavorite(hero.id)}
		<section
			aria-label="Featured Spotlight: {hero.title}"
			class="relative w-full rounded-3xl overflow-hidden bg-surface border border-edge shadow-2xl min-h-[260px] sm:min-h-[320px] md:min-h-[370px] flex items-end p-5 sm:p-7 md:p-10"
		>
			<!-- Full-Bleed Backdrop Artwork + GPU-Composited Gradients -->
			<div class="absolute inset-0 z-0 pointer-events-none">
				<img
					src={hero.artworkUrl}
					alt={hero.title}
					class="w-full h-full object-cover object-center opacity-55 scale-[1.02] will-change-transform"
				/>
				<div class="absolute inset-0 bg-gradient-to-t from-canvas via-canvas/75 to-black/25"></div>
				<div class="absolute inset-0 bg-gradient-to-r from-canvas via-canvas/70 to-transparent"></div>
			</div>

			<!-- Spotlight Content -->
			<div class="relative z-10 max-w-2xl space-y-3.5">
				<div class="flex flex-wrap items-center gap-2">
					<Badge variant="info">Spotlight · {hero.kind === 'series' ? 'TV Series' : 'Movie'}</Badge>
					{#if hero.resolutionBadge}
						<Badge variant="success">{hero.resolutionBadge}</Badge>
					{/if}
					{#if hero.contentRating && hero.contentRating !== 'NotRated'}
						<span class="px-2 py-0.5 rounded text-[10px] font-bold bg-surface-elevated text-ink-secondary border border-edge">
							{hero.contentRating}
						</span>
					{/if}
					{#if hero.year}
						<span class="text-xs text-ink-secondary font-medium">{hero.year}</span>
					{/if}
					{#if hero.durationSecs && hero.durationSecs > 0}
						<span class="text-xs text-ink-secondary">• {mediaStore.formatDuration(hero.durationSecs)}</span>
					{/if}
					{#if hero.communityRating}
						<span class="text-xs font-bold text-amber-400">★ {hero.communityRating.toFixed(1)}</span>
					{/if}
				</div>

				<h1 class="text-2xl sm:text-3xl md:text-5xl font-extrabold text-ink tracking-tight leading-tight">
					{hero.title}
				</h1>

				{#if hero.tagline}
					<p class="text-xs sm:text-sm font-medium text-accent italic">
						"{hero.tagline}"
					</p>
				{/if}

				{#if hero.overview}
					<p class="text-xs sm:text-sm text-ink-secondary line-clamp-3 max-w-xl leading-relaxed">
						{hero.overview}
					</p>
				{/if}

				{#if hero.genres.length > 0}
					<div class="flex flex-wrap gap-1.5">
						{#each hero.genres.slice(0, 4) as g}
							<span class="px-2 py-0.5 rounded-full text-[11px] bg-surface-elevated/90 text-ink-secondary border border-edge">{mediaStore.normalizeGenreLabel(g)}</span>
						{/each}
					</div>
				{/if}

				<!-- Quick Actions: Play/Resume, Favorite, Details -->
				<div class="flex flex-wrap items-center gap-2.5 pt-1">
					<Button
						variant="primary"
						size="md"
						onclick={() => handlePlay(hero.playMediaId, hero.playVersionId)}
					>
						<svg class="w-4 h-4 mr-2 fill-current" viewBox="0 0 24 24">
							<path d="M8 5v14l11-7z" />
						</svg>
						{heroProg > 0 && !heroCompleted ? `Resume (${Math.round(heroProg * 100)}%)` : 'Play Now'}
					</Button>

					<Button
						variant={heroFav ? 'primary' : 'secondary'}
						size="md"
						onclick={() => { void mediaStore.toggleFavorite(hero.id); }}
					>
						<svg class="w-4 h-4 mr-1.5 {heroFav ? 'fill-current' : ''}" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4.318 6.318a4.5 4.5 0 000 6.364L12 20.364l7.682-7.682a4.5 4.5 0 00-6.364-6.364L12 7.636l-1.318-1.318a4.5 4.5 0 00-6.364 0z" />
						</svg>
						{heroFav ? 'In My List' : '+ My List'}
					</Button>

					<Button
						variant="outline"
						size="md"
						onclick={() => {
							if (hero.movie) mediaStore.selectMovie(hero.movie);
							else if (hero.series) mediaStore.selectSeries(hero.series);
						}}
					>
						<svg class="w-4 h-4 mr-1.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M13 16h-1v-4h-1m1-4h.01M21 12a9 9 0 11-18 0 9 9 0 0118 0z" />
						</svg>
						More Details
					</Button>
				</div>
			</div>
		</section>
	{/if}

	<!-- Continue Watching Horizontal Carousel Row (FR-MED-007) -->
	{#if mediaStore.continueWatching.length > 0 && !mediaStore.hasActiveFilters && (mediaStore.activeDomain === 'all' || mediaStore.activeDomain === 'movies' || mediaStore.activeDomain === 'series')}
		<MediaCarouselRow
			title="Continue Watching"
			countLabel="{mediaStore.continueWatching.length} in progress"
		>
			{#snippet icon()}
				<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M14.752 11.168l-3.197-2.132A1 1 0 0010 9.87v4.263a1 1 0 001.555.832l3.197-2.132a1 1 0 000-1.664z" />
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M21 12a9 9 0 11-18 0 9 9 0 0118 0z" />
				</svg>
			{/snippet}
			{#each mediaStore.continueWatching as item}
				{@const meta = resolveMediaMetadata(item.media_id)}
				<div class="w-60 sm:w-64 shrink-0 snap-start">
					<PosterCard
						title={meta.title}
						subtitle="{meta.subtitle ? `${meta.subtitle} • ` : ''}{Math.round(item.progress_ratio * 100)}% • {mediaStore.formatDuration(Math.max(0, item.duration_secs - item.position_secs))} left"
						posterPath={mediaApi.getThumbnailUrl(item.media_id)}
						aspectClass="aspect-video"
						progressRatio={item.progress_ratio}
						isFavorite={mediaStore.isFavorite(item.media_id)}
						onToggleFavorite={() => { void mediaStore.toggleFavorite(item.media_id); }}
						onPlay={() => handlePlay(item.media_id, meta.versionId, meta.title, meta.subtitle)}
						onClick={() => handlePlay(item.media_id, meta.versionId, meta.title, meta.subtitle)}
					/>
				</div>
			{/each}
		</MediaCarouselRow>
	{/if}

	<!-- Next Up Horizontal Carousel Row (FR-MED-008) -->
	{#if mediaStore.nextUp.length > 0 && !mediaStore.hasActiveFilters && (mediaStore.activeDomain === 'all' || mediaStore.activeDomain === 'series')}
		<MediaCarouselRow
			title="Next Up"
			countLabel="{mediaStore.nextUp.length} episodes"
			viewAllLabel="All Episodes"
			onViewAll={() => { mediaStore.activeDomain = 'episodes'; }}
		>
			{#snippet icon()}
				<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M9 5l7 7-7 7" />
				</svg>
			{/snippet}
			{#each mediaStore.nextUp as ep}
				{@const parentSeries = mediaStore.series.find((s) => s.id === ep.series_id)}
				<div class="w-64 sm:w-72 shrink-0 snap-start">
					<PosterCard
						title={parentSeries ? `${parentSeries.title} — ${ep.title}` : ep.title}
						subtitle="S{ep.season_number} • E{ep.episode_number} · {mediaStore.formatDuration(ep.duration_secs)}"
						posterPath={ep.thumbnail_path || mediaApi.getThumbnailUrl(ep.id)}
						aspectClass="aspect-video"
						resolutionBadge={mediaStore.getResolutionBadge(ep.versions)}
						progressRatio={mediaStore.getProgressRatio(ep.id)}
						isCompleted={mediaStore.isCompleted(ep.id)}
						onPlay={() => handlePlay(ep.id, ep.versions[0]?.version_id)}
						onClick={() => {
							if (parentSeries) mediaStore.selectSeries(parentSeries);
							else handlePlay(ep.id, ep.versions[0]?.version_id);
						}}
					/>
				</div>
			{/each}
		</MediaCarouselRow>
	{/if}

	<!-- Home Netflix Multi-Row Shelves (Favorites, Recently Added, Movies, TV Shows) -->
	{#if mediaStore.activeDomain === 'all'}
		<div class="space-y-8">
			{#if mediaStore.favoriteItems.length > 0}
				<MediaCarouselRow title="My List & Favorites" count={mediaStore.favoriteItems.length}>
					{#snippet icon()}
						<svg class="w-4 h-4 fill-current text-rose-500" viewBox="0 0 24 24">
							<path d="M12 21.35l-1.45-1.32C5.4 15.36 2 12.28 2 8.5 2 5.42 4.42 3 7.5 3c1.74 0 3.41.81 4.5 2.09C13.09 3.81 14.76 3 16.5 3 19.58 3 22 5.42 22 8.5c0 3.78-3.4 6.86-8.55 11.54L12 21.35z" />
						</svg>
					{/snippet}
					{#each mediaStore.favoriteItems as item}
						{@const firstEp = item.series?.seasons?.[0]?.episodes?.[0]}
						<div class="{item.aspectClass === 'aspect-[2/3]' ? 'w-40 sm:w-44' : 'w-60 sm:w-64'} shrink-0 snap-start">
							<PosterCard
								title={item.title}
								subtitle={item.subtitle}
								posterPath={item.posterUrl}
								aspectClass={item.aspectClass}
								resolutionBadge={item.resolutionBadge}
								progressRatio={item.progressRatio}
								isCompleted={item.isCompleted}
								isFavorite={true}
								communityRating={item.communityRating}
								onToggleFavorite={() => { void mediaStore.toggleFavorite(item.id); }}
								onPlay={() => {
									if (item.movie) handlePlay(item.movie.id, item.movie.versions[0]?.version_id);
									else if (firstEp) handlePlay(firstEp.id, firstEp.versions[0]?.version_id);
								}}
								onClick={() => {
									if (item.movie) mediaStore.selectMovie(item.movie);
									else if (item.series) mediaStore.selectSeries(item.series);
								}}
							/>
						</div>
					{/each}
				</MediaCarouselRow>
			{/if}

			{#if mediaStore.recommendations && mediaStore.recommendations.items.length > 0}
				<MediaCarouselRow
					title={mediaStore.recommendations.reason || 'Recommended for You'}
					count={mediaStore.recommendations.items.length}
					countLabel={mediaStore.recommendations.top_genres.slice(0, 3).join(' · ')}
				>
					{#snippet icon()}
						<svg class="w-4 h-4 text-accent" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M5 3v4M3 5h4M6 17v4m-2-2h4m5-16l2.286 6.857L21 12l-5.714 2.143L13 21l-2.286-6.857L5 12l5.714-2.143L13 3z" />
						</svg>
					{/snippet}
					{#each mediaStore.recommendations.items as rec}
						{@const matchedMovie = rec.kind === 'movie' ? mediaStore.movies.find((m) => m.id === rec.id) : undefined}
						{@const matchedSeries = rec.kind === 'series' ? mediaStore.series.find((s) => s.id === rec.id) : undefined}
						<div class="{rec.poster_path ? 'w-40 sm:w-44' : 'w-60 sm:w-64'} shrink-0 snap-start">
							<PosterCard
								title={rec.title}
								subtitle={rec.match_reason || rec.subtitle}
								posterPath={mediaStore.resolvePosterUrl(rec.kind === 'series' ? 'series' : 'movie', rec.id, rec.poster_path, rec.play_media_id)}
								aspectClass={rec.poster_path ? 'aspect-[2/3]' : 'aspect-video'}
								isFavorite={mediaStore.isFavorite(rec.id)}
								communityRating={rec.community_rating}
								onToggleFavorite={() => { void mediaStore.toggleFavorite(rec.id); }}
								onPlay={() => handlePlay(rec.play_media_id, rec.play_version_id ?? undefined, rec.title, rec.subtitle)}
								onClick={() => {
									if (matchedMovie) mediaStore.selectMovie(matchedMovie);
									else if (matchedSeries) mediaStore.selectSeries(matchedSeries);
									else handlePlay(rec.play_media_id, rec.play_version_id ?? undefined, rec.title, rec.subtitle);
								}}
							/>
						</div>
					{/each}
				</MediaCarouselRow>
			{/if}

			{#if mediaStore.playlists.length > 0 || mediaStore.collections.length > 0}
				<MediaCarouselRow
					title="Custom Playlists & Collections"
					count={mediaStore.playlists.length + mediaStore.collections.length}
					viewAllLabel="Manage Lists"
					onViewAll={() => { mediaStore.activeDomain = 'playlists'; }}
				>
					{#snippet icon()}
						<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 6h16M4 10h16M4 14h10M4 18h6" />
						</svg>
					{/snippet}
					{#each mediaStore.playlists as pl}
						<div class="w-64 shrink-0 snap-start rounded-2xl border border-edge bg-surface p-4 flex flex-col justify-between gap-3">
							<div>
								<div class="flex items-center justify-between gap-2">
									<Badge variant="info" size="sm">Playlist</Badge>
									<span class="text-[11px] text-ink-muted">{pl.item_count} item(s)</span>
								</div>
								<h4 class="text-sm font-bold text-ink mt-2 truncate">{pl.name}</h4>
								<p class="text-xs text-ink-muted line-clamp-1 mt-0.5">{pl.description || `Ordered ${pl.media_domain} queue`}</p>
							</div>
							<div class="flex items-center gap-2">
								<Button size="sm" variant="primary" disabled={pl.item_count === 0} onclick={() => startPlaylistPlayback(pl, 0)}>
									Play Queue
								</Button>
								<Button size="sm" variant="ghost" onclick={() => { mediaStore.activeDomain = 'playlists'; }}>
									Edit
								</Button>
							</div>
						</div>
					{/each}
					{#each mediaStore.collections as col}
						<div class="w-64 shrink-0 snap-start rounded-2xl border border-edge bg-surface p-4 flex flex-col justify-between gap-3">
							<div>
								<div class="flex items-center justify-between gap-2">
									<Badge variant="neutral" size="sm">Collection</Badge>
									<span class="text-[11px] text-ink-muted">{col.item_count} item(s)</span>
								</div>
								<h4 class="text-sm font-bold text-ink mt-2 truncate">{col.name}</h4>
								<p class="text-xs text-ink-muted line-clamp-1 mt-0.5">{col.description || 'Curated media group'}</p>
							</div>
							<Button size="sm" variant="secondary" onclick={() => { mediaStore.activeDomain = 'playlists'; }}>
								Open Collection
							</Button>
						</div>
					{/each}
				</MediaCarouselRow>
			{/if}

			{#if mediaStore.recentlyAdded.length > 0}
				<MediaCarouselRow title="Recently Added" count={mediaStore.recentlyAdded.length}>
					{#snippet icon()}
						<svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 8v4l3 3m6-3a9 9 0 11-18 0 9 9 0 0118 0z" />
						</svg>
					{/snippet}
					{#each mediaStore.recentlyAdded as item}
						{@const firstEp = item.series?.seasons?.[0]?.episodes?.[0]}
						<div class="{item.aspectClass === 'aspect-[2/3]' ? 'w-40 sm:w-44' : 'w-60 sm:w-64'} shrink-0 snap-start">
							<PosterCard
								title={item.title}
								subtitle={item.subtitle}
								posterPath={item.posterUrl}
								aspectClass={item.aspectClass}
								resolutionBadge={item.resolutionBadge}
								progressRatio={item.progressRatio}
								isCompleted={item.isCompleted}
								isFavorite={mediaStore.isFavorite(item.id)}
								communityRating={item.communityRating}
								onToggleFavorite={() => { void mediaStore.toggleFavorite(item.id); }}
								onPlay={() => {
									if (item.movie) handlePlay(item.movie.id, item.movie.versions[0]?.version_id);
									else if (firstEp) handlePlay(firstEp.id, firstEp.versions[0]?.version_id);
								}}
								onClick={() => {
									if (item.movie) mediaStore.selectMovie(item.movie);
									else if (item.series) mediaStore.selectSeries(item.series);
								}}
							/>
						</div>
					{/each}
				</MediaCarouselRow>
			{/if}

			{#if mediaStore.filteredMovies.length > 0}
				<MediaCarouselRow
					title="Movies"
					count={mediaStore.filteredMovies.length}
					viewAllLabel="All Movies"
					onViewAll={() => { mediaStore.activeDomain = 'movies'; }}
				>
					{#each mediaStore.filteredMovies as movie}
						<div class="{movie.poster_path ? 'w-40 sm:w-44' : 'w-60 sm:w-64'} shrink-0 snap-start">
							<PosterCard
								title={movie.title}
								subtitle="{movie.release_year || ''}{movie.duration_secs ? ` • ${mediaStore.formatDuration(movie.duration_secs)}` : ''}"
								metaLine={mediaStore.getVersionMetaLine(movie.versions, movie.file_id)}
								fileTooltip={mediaStore.getFileBasename(movie.versions[0]?.file_id || movie.file_id)}
								posterPath={mediaStore.resolvePosterUrl('movie', movie.id, movie.poster_path)}
								aspectClass={movie.poster_path ? 'aspect-[2/3]' : 'aspect-video'}
								resolutionBadge={mediaStore.getResolutionBadge(movie.versions)}
								remoteNodeBadge={movie.id.startsWith('fed__') ? 'Remote Node' : ''}
								progressRatio={mediaStore.getProgressRatio(movie.id)}
								isCompleted={mediaStore.isCompleted(movie.id)}
								isFavorite={mediaStore.isFavorite(movie.id)}
								communityRating={movie.community_rating}
								onToggleFavorite={() => { void mediaStore.toggleFavorite(movie.id); }}
								onPlay={() => handlePlay(movie.id, movie.versions[0]?.version_id)}
								onClick={() => mediaStore.selectMovie(movie)}
							/>
						</div>
					{/each}
				</MediaCarouselRow>
			{/if}

			{#if mediaStore.filteredSeries.length > 0}
				<MediaCarouselRow
					title="TV Shows"
					count={mediaStore.filteredSeries.length}
					viewAllLabel="All Series"
					onViewAll={() => { mediaStore.activeDomain = 'series'; }}
				>
					{#each mediaStore.filteredSeries as show}
						{@const epTotal = show.seasons.reduce((n, s) => n + s.episodes.length, 0)}
						{@const firstEp = show.seasons?.[0]?.episodes?.[0]}
						<div class="{show.poster_path ? 'w-40 sm:w-44' : 'w-60 sm:w-64'} shrink-0 snap-start">
							<PosterCard
								title={show.title}
								subtitle="{show.first_aired_year ? `${show.first_aired_year} • ` : ''}{show.seasons.length}S · {epTotal} Ep"
								posterPath={mediaStore.resolvePosterUrl('series', show.id, show.poster_path, firstEp?.id)}
								aspectClass={show.poster_path ? 'aspect-[2/3]' : 'aspect-video'}
								resolutionBadge={firstEp ? mediaStore.getResolutionBadge(firstEp.versions) : ''}
								isFavorite={mediaStore.isFavorite(show.id)}
								communityRating={show.community_rating}
								onToggleFavorite={() => { void mediaStore.toggleFavorite(show.id); }}
								onPlay={() => {
									if (firstEp) handlePlay(firstEp.id, firstEp.versions[0]?.version_id);
									else mediaStore.selectSeries(show);
								}}
								onClick={() => mediaStore.selectSeries(show)}
							/>
						</div>
					{/each}
				</MediaCarouselRow>
			{/if}

			{#if mediaStore.filteredMovies.length === 0 && mediaStore.filteredSeries.length === 0}
				<div class="text-center py-16 bg-surface/60 rounded-2xl border border-edge p-8">
					<svg class="w-12 h-12 text-ink-muted mx-auto mb-3" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M7 4v16M17 4v16M3 8h4m10 0h4M3 12h18M3 16h4m10 0h4M4 20h16a1 1 0 001-1V5a1 1 0 00-1-1H4a1 1 0 00-1 1v14a1 1 0 001 1z" />
					</svg>
					<h3 class="text-base font-semibold text-ink">
						{mediaStore.hasActiveFilters ? 'No matching titles found' : 'Your cinema library is ready'}
					</h3>
					<p class="text-xs text-ink-muted max-w-sm mx-auto mt-1 mb-4">
						{mediaStore.hasActiveFilters
							? 'Try clearing your search or facet filters.'
							: 'Onboard storage folders and scan your media library to unlock your home carousels.'}
					</p>
					{#if mediaStore.hasActiveFilters}
						<div class="flex flex-wrap items-center justify-center gap-3">
							<Button variant="secondary" size="sm" onclick={() => mediaStore.clearFilters()}>
								Reset Filters
							</Button>
						</div>
					{:else}
						<div class="flex flex-wrap items-center justify-center gap-3">
							<Button variant="primary" size="sm" onclick={() => mediaStore.openScannerModal()}>
								Scan Library Now
							</Button>
							<Button variant="outline" size="sm" onclick={() => (window.location.hash = '#storage')}>
								Onboard Storage Roots
							</Button>
						</div>
					{/if}
				</div>
			{/if}
		</div>
	{:else}
		<!-- Active Single-Domain Catalog View -->
		<div class="space-y-4">
		<div class="flex items-center justify-between border-b border-edge pb-2">
			<h2 class="text-lg font-bold text-ink capitalize">
				{mediaStore.activeDomain === 'series'
					? 'TV Shows & Episodes'
					: mediaStore.activeDomain === 'episodes'
						? 'All Episodes & Videos'
						: mediaStore.activeDomain === 'playlists'
							? 'Collections & Custom Playlists'
							: mediaStore.activeDomain}
			</h2>
			<span class="text-xs text-ink-muted">
				{#if mediaStore.activeDomain === 'movies'}
					Showing {mediaStore.filteredMovies.length} movies
				{:else if mediaStore.activeDomain === 'series'}
					Showing {mediaStore.filteredSeries.length} series · {mediaStore.filteredEpisodes.length} episodes
				{:else if mediaStore.activeDomain === 'episodes'}
					Showing {mediaStore.filteredEpisodes.length} episodes &amp; videos
				{:else if mediaStore.activeDomain === 'playlists'}
					{mediaStore.playlists.length} playlists · {mediaStore.collections.length} collections
				{:else if mediaStore.activeDomain === 'music'}
					Showing {mediaStore.filteredTracks.length} tracks
				{:else if mediaStore.activeDomain === 'photos'}
					Showing {mediaStore.filteredPhotos.length} photos
				{/if}
			</span>
		</div>

		<!-- Movies Grid / List -->
		{#if mediaStore.activeDomain === 'movies'}
			{#if mediaStore.filteredMovies.length > 0}
				{#if mediaStore.viewMode === 'list'}
					<div class="bg-surface border border-edge rounded-2xl overflow-hidden divide-y divide-edge">
						{#each mediaStore.filteredMovies as movie}
							{@const v = movie.versions[0]}
							<div class="p-3 sm:p-4 flex flex-col sm:flex-row sm:items-center justify-between gap-3 hover:bg-surface-elevated transition-colors">
								<div class="flex items-center gap-3 min-w-0">
									<img
										src={mediaStore.resolvePosterUrl('movie', movie.id, movie.poster_path)}
										alt={movie.title}
										class="w-24 h-14 object-cover rounded-xl bg-surface-inset border border-edge shrink-0"
										loading="lazy"
									/>
									<div class="min-w-0">
										<div class="text-sm font-bold text-ink truncate">{movie.title}</div>
										<div class="text-xs text-ink-muted flex flex-wrap items-center gap-1.5 mt-0.5">
											{#if movie.release_year}<span>{movie.release_year}</span>{/if}
											{#if movie.duration_secs}<span>• {mediaStore.formatDuration(movie.duration_secs)}</span>{/if}
											{#if v}<span class="font-mono text-accent font-semibold">• {mediaStore.getVersionMetaLine(movie.versions, movie.file_id)}</span>{/if}
										</div>
										{#if mediaStore.getFileBasename(v?.file_id || movie.file_id)}
											<p class="text-[11px] font-mono text-ink-secondary/80 truncate mt-0.5" title={v?.file_id || movie.file_id}>
												File: {mediaStore.getFileBasename(v?.file_id || movie.file_id)}
											</p>
										{/if}
										{#if movie.overview}
											<p class="text-xs text-ink-muted line-clamp-1 mt-1">{movie.overview}</p>
										{/if}
									</div>
								</div>
								<div class="flex items-center gap-2 shrink-0">
									<Button size="sm" variant="secondary" onclick={() => mediaStore.selectMovie(movie)}>
										Details
									</Button>
									<Button size="sm" variant="primary" onclick={() => handlePlay(movie.id, v?.version_id)}>
										Play
									</Button>
								</div>
							</div>
						{/each}
					</div>
				{:else}
					<div class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 gap-4">
						{#each mediaStore.filteredMovies as movie}
							<PosterCard
								title={movie.title}
								subtitle="{movie.release_year || ''}{movie.duration_secs ? ` • ${mediaStore.formatDuration(movie.duration_secs)}` : ''}"
								metaLine={mediaStore.getVersionMetaLine(movie.versions, movie.file_id)}
								fileTooltip={mediaStore.getFileBasename(movie.versions[0]?.file_id || movie.file_id)}
								posterPath={mediaStore.resolvePosterUrl('movie', movie.id, movie.poster_path)}
								aspectClass={movie.poster_path ? 'aspect-[2/3]' : 'aspect-video'}
								resolutionBadge={mediaStore.getResolutionBadge(movie.versions)}
								remoteNodeBadge={movie.id.startsWith('fed__') ? 'Remote Node' : ''}
								progressRatio={mediaStore.getProgressRatio(movie.id)}
								isCompleted={mediaStore.isCompleted(movie.id)}
								isFavorite={mediaStore.isFavorite(movie.id)}
								communityRating={movie.community_rating}
								onToggleFavorite={() => { void mediaStore.toggleFavorite(movie.id); }}
								onPlay={() => handlePlay(movie.id, movie.versions[0]?.version_id)}
								onClick={() => mediaStore.selectMovie(movie)}
							/>
						{/each}
					</div>
				{/if}
			{:else}
				<div class="text-center py-16 bg-surface/60 rounded-2xl border border-edge p-8">
					<svg class="w-12 h-12 text-ink-muted mx-auto mb-3" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M7 4v16M17 4v16M3 8h4m10 0h4M3 12h18M3 16h4m10 0h4M4 20h16a1 1 0 001-1V5a1 1 0 00-1-1H4a1 1 0 00-1 1v14a1 1 0 001 1z" />
					</svg>
					<h3 class="text-base font-semibold text-ink">No movies found</h3>
					<p class="text-xs text-ink-muted max-w-sm mx-auto mt-1 mb-4">
						{mediaStore.searchQuery ? 'No movies matched your search filter.' : 'Run a library scan to discover movies across enrolled storage roots.'}
					</p>
					{#if !mediaStore.searchQuery}
						<div class="flex items-center justify-center gap-3">
							<Button variant="primary" size="sm" onclick={() => mediaStore.openScannerModal()}>
								Scan Library Now
							</Button>
							<Button variant="outline" size="sm" onclick={() => (window.location.hash = '#storage')}>
								Onboard Storage Roots
							</Button>
						</div>
					{/if}
				</div>
			{/if}

		<!-- TV Series & Direct Episodes Browser -->
		{:else if mediaStore.activeDomain === 'series'}
			{#if mediaStore.filteredSeries.length > 0}
				<div class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 gap-4">
					{#each mediaStore.filteredSeries as show}
						{@const epTotal = show.seasons.reduce((n, s) => n + s.episodes.length, 0)}
						{@const firstEp = show.seasons?.[0]?.episodes?.[0]}
						<PosterCard
							title={show.title}
							subtitle="{show.first_aired_year ? `${show.first_aired_year} • ` : ''}{show.seasons.length} Season{show.seasons.length !== 1 ? 's' : ''} · {epTotal} Ep"
							posterPath={mediaStore.resolvePosterUrl('series', show.id, show.poster_path, firstEp?.id)}
							aspectClass={show.poster_path ? 'aspect-[2/3]' : 'aspect-video'}
							resolutionBadge={firstEp ? mediaStore.getResolutionBadge(firstEp.versions) : ''}
							isFavorite={mediaStore.isFavorite(show.id)}
							communityRating={show.community_rating}
							onToggleFavorite={() => { void mediaStore.toggleFavorite(show.id); }}
							onPlay={() => {
								if (firstEp) handlePlay(firstEp.id, firstEp.versions[0]?.version_id);
								else mediaStore.selectSeries(show);
							}}
							onClick={() => mediaStore.selectSeries(show)}
						/>
					{/each}
				</div>

				<!-- Direct All-Episodes Browser Right Below Shows for 1-Click Access -->
				{#if mediaStore.filteredEpisodes.length > 0}
					<div class="pt-4 space-y-3">
						<div class="flex items-center justify-between">
							<h3 class="text-sm font-bold text-ink uppercase tracking-wider">
								All Indexed Episodes ({mediaStore.filteredEpisodes.length})
							</h3>
							<span class="text-xs text-ink-muted">Click any episode to play, cast, or inspect streams</span>
						</div>
						{#if mediaStore.viewMode === 'list'}
							<div class="bg-surface border border-edge rounded-2xl overflow-hidden divide-y divide-edge">
								{#each mediaStore.filteredEpisodes as item}
									{@const ep = item.episode}
									{@const v = ep.versions[0]}
									{@const prog = mediaStore.getProgressRatio(ep.id)}
									<div class="p-3 sm:p-4 flex flex-col sm:flex-row sm:items-center justify-between gap-3 hover:bg-surface-elevated transition-colors">
										<div class="flex items-center gap-3 min-w-0">
											<img
												src={mediaApi.getThumbnailUrl(ep.id)}
												alt={ep.title}
												class="w-28 h-16 object-cover rounded-xl bg-surface-inset border border-edge shrink-0"
												loading="lazy"
											/>
											<div class="min-w-0">
												<div class="text-xs font-semibold text-accent">
													{item.series.title} · S{ep.season_number} E{ep.episode_number}
												</div>
												<div class="text-sm font-bold text-ink truncate">{ep.title}</div>
												<div class="text-xs text-ink-muted flex flex-wrap items-center gap-1.5 mt-0.5">
													<span>{mediaStore.formatDuration(ep.duration_secs)}</span>
													{#if v}
														<span>• {v.resolution} {v.video_codec}</span>
														<span>• {v.audio_streams?.length ?? 0} Audio · {v.subtitle_streams?.length ?? 0} Sub</span>
													{/if}
													{#if prog > 0}
														<span class="text-accent font-semibold">• {Math.round(prog * 100)}%</span>
													{/if}
												</div>
											</div>
										</div>
										<div class="flex items-center gap-2 shrink-0">
											<Button size="sm" variant="secondary" onclick={() => mediaStore.selectSeries(item.series)}>
												Series Details
											</Button>
											<Button
												size="sm"
												variant="secondary"
												onclick={() => {
													if (castStore.selectedTarget) {
														void castStore.handoverPlayback({
															target_id: castStore.selectedTarget.id,
															media_id: ep.id,
															version_id: v?.version_id,
															title: `${item.series.title} — ${ep.title}`,
															subtitle: `Season ${ep.season_number} • Episode ${ep.episode_number}`,
															duration_secs: ep.duration_secs
														});
													} else {
														castStore.openPicker(true);
													}
												}}
											>
												Cast
											</Button>
											<Button size="sm" variant="primary" onclick={() => handlePlay(ep.id, v?.version_id)}>
												Play
											</Button>
										</div>
									</div>
								{/each}
							</div>
						{:else}
							<div class="grid grid-cols-1 sm:grid-cols-2 md:grid-cols-3 lg:grid-cols-4 gap-4">
								{#each mediaStore.filteredEpisodes as item}
									{@const ep = item.episode}
									<PosterCard
										title="{item.series.title} — {ep.title}"
										subtitle="S{ep.season_number} • E{ep.episode_number} · {mediaStore.formatDuration(ep.duration_secs)}"
										posterPath={mediaApi.getThumbnailUrl(ep.id)}
										aspectClass="aspect-video"
										resolutionBadge={mediaStore.getResolutionBadge(ep.versions)}
										progressRatio={mediaStore.getProgressRatio(ep.id)}
										isCompleted={mediaStore.isCompleted(ep.id)}
										onPlay={() => handlePlay(ep.id, ep.versions[0]?.version_id)}
										onClick={() => handlePlay(ep.id, ep.versions[0]?.version_id)}
									/>
								{/each}
							</div>
						{/if}
					</div>
				{/if}
			{:else}
				<div class="text-center py-16 bg-surface/60 rounded-2xl border border-edge p-8">
					<svg class="w-12 h-12 text-ink-muted mx-auto mb-3" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M9.75 17L9 20l-1 1h8l-1-1-.75-3M3 13h18M5 17h14a2 2 0 002-2V5a2 2 0 00-2-2H5a2 2 0 00-2 2v10a2 2 0 002 2z" />
					</svg>
					<h3 class="text-base font-semibold text-ink">No TV series found</h3>
					<p class="text-xs text-ink-muted max-w-sm mx-auto mt-1 mb-4">
						{mediaStore.searchQuery ? 'No series matched your query.' : 'Run a library scan on your TV series directories.'}
					</p>
					{#if !mediaStore.searchQuery}
						<div class="flex items-center justify-center gap-3">
							<Button variant="primary" size="sm" onclick={() => mediaStore.openScannerModal()}>
								Scan Library Now
							</Button>
							<Button variant="outline" size="sm" onclick={() => (window.location.hash = '#storage')}>
								Onboard Storage Roots
							</Button>
						</div>
					{/if}
				</div>
			{/if}

		<!-- Direct All Episodes & Videos Tab -->
		{:else if mediaStore.activeDomain === 'episodes'}
			{#if mediaStore.filteredEpisodes.length > 0}
				{#if mediaStore.viewMode === 'list'}
					<div class="bg-surface border border-edge rounded-2xl overflow-hidden divide-y divide-edge">
						{#each mediaStore.filteredEpisodes as item}
							{@const ep = item.episode}
							{@const v = ep.versions[0]}
							<div class="p-3 sm:p-4 flex flex-col sm:flex-row sm:items-center justify-between gap-3 hover:bg-surface-elevated transition-colors">
								<div class="flex items-center gap-3 min-w-0">
									<img
										src={mediaApi.getThumbnailUrl(ep.id)}
										alt={ep.title}
										class="w-28 h-16 object-cover rounded-xl bg-surface-inset border border-edge shrink-0"
										loading="lazy"
									/>
									<div class="min-w-0">
										<div class="text-xs font-semibold text-accent">
											{item.series.title} · S{ep.season_number} E{ep.episode_number}
										</div>
										<div class="text-sm font-bold text-ink truncate">{ep.title}</div>
										<div class="text-xs text-ink-muted flex flex-wrap items-center gap-1.5 mt-0.5">
											<span>{mediaStore.formatDuration(ep.duration_secs)}</span>
											{#if v}
												<span>• {v.resolution} {v.video_codec}</span>
												<span>• {v.audio_streams?.length ?? 0} Audio · {v.subtitle_streams?.length ?? 0} Sub</span>
												<span class="hidden lg:inline font-mono opacity-75 truncate max-w-xs">• {v.file_id}</span>
											{/if}
										</div>
									</div>
								</div>
								<div class="flex items-center gap-2 shrink-0">
									<Button size="sm" variant="secondary" onclick={() => mediaStore.selectSeries(item.series)}>
										Details
									</Button>
									<Button size="sm" variant="primary" onclick={() => handlePlay(ep.id, v?.version_id)}>
										Play
									</Button>
								</div>
							</div>
						{/each}
					</div>
				{:else}
					<div class="grid grid-cols-1 sm:grid-cols-2 md:grid-cols-3 lg:grid-cols-4 gap-4">
						{#each mediaStore.filteredEpisodes as item}
							{@const ep = item.episode}
							<PosterCard
								title="{item.series.title} — {ep.title}"
								subtitle="S{ep.season_number} • E{ep.episode_number} · {mediaStore.formatDuration(ep.duration_secs)}"
								posterPath={mediaApi.getThumbnailUrl(ep.id)}
								aspectClass="aspect-video"
								resolutionBadge={mediaStore.getResolutionBadge(ep.versions)}
								progressRatio={mediaStore.getProgressRatio(ep.id)}
								isCompleted={mediaStore.isCompleted(ep.id)}
								onPlay={() => handlePlay(ep.id, ep.versions[0]?.version_id)}
								onClick={() => handlePlay(ep.id, ep.versions[0]?.version_id)}
							/>
						{/each}
					</div>
				{/if}
			{:else}
				<div class="text-center py-16 bg-surface/60 rounded-2xl border border-edge p-8">
					<h3 class="text-base font-semibold text-ink">No episodes or videos found</h3>
					<p class="text-xs text-ink-muted max-w-sm mx-auto mt-1 mb-4">
						Run a library scan to index series episodes across your storage roots.
					</p>
					<Button variant="primary" size="sm" onclick={() => mediaStore.openScannerModal()}>
						Scan Library Now
					</Button>
				</div>
			{/if}

		<!-- Collections & Ordered Playlists Workspace -->
		{:else if mediaStore.activeDomain === 'playlists'}
			<div class="grid grid-cols-1 xl:grid-cols-2 gap-6">
				<!-- Ordered Playlists -->
				<section class="bg-surface border border-edge rounded-2xl p-4 sm:p-5 space-y-4">
					<div class="flex flex-wrap items-center justify-between gap-2">
						<div>
							<h3 class="text-base font-bold text-ink">Ordered Playlists</h3>
							<p class="text-xs text-ink-muted">Build video &amp; music queues that play sequentially.</p>
						</div>
						<form
							class="flex items-center gap-2"
							onsubmit={(e) => {
								e.preventDefault();
								const name = newPlaylistTitle.trim();
								if (!name) return;
								newPlaylistTitle = '';
								void mediaStore.createPlaylist(name, '', 'mixed');
							}}
						>
							<input
								type="text"
								aria-label="New playlist title"
								bind:value={newPlaylistTitle}
								placeholder="New playlist name..."
								class="px-3 py-1.5 bg-surface-elevated border border-edge rounded-xl text-xs text-ink placeholder-ink-muted focus:outline-none focus:border-accent w-44"
							/>
							<Button type="submit" size="sm" variant="primary">Create</Button>
						</form>
					</div>

					{#if mediaStore.playlists.length === 0}
						<div class="text-center py-10 border border-dashed border-edge rounded-xl text-xs text-ink-muted">
							No playlists yet. Create one above or use <strong>+ Playlist / Collection</strong> on any media item.
						</div>
					{:else}
						<div class="space-y-4">
							{#each mediaStore.playlists as pl}
								<div class="rounded-xl border border-edge bg-surface-inset p-3.5 space-y-3">
									<div class="flex flex-wrap items-center justify-between gap-2">
										<div class="min-w-0">
											<div class="flex items-center gap-2">
												<h4 class="text-sm font-bold text-ink truncate">{pl.name}</h4>
												<Badge variant="info" size="sm">{pl.item_count} item(s)</Badge>
												{#if pl.stale_count > 0}
													<Badge variant="warning" size="sm">{pl.stale_count} missing</Badge>
												{/if}
											</div>
										</div>
										<div class="flex items-center gap-1.5">
											<Button
												size="sm"
												variant="primary"
												disabled={pl.items.filter((i) => i.available).length === 0}
												onclick={() => startPlaylistPlayback(pl, 0)}
											>
												Play Queue
											</Button>
											{#if pl.stale_count > 0}
												<Button size="sm" variant="secondary" onclick={() => { void mediaStore.cleanupPlaylist(pl.id); }}>
													Prune Missing
												</Button>
											{/if}
											<Button size="sm" variant="ghost" onclick={() => { void mediaStore.deletePlaylist(pl.id); }}>
												Delete
											</Button>
										</div>
									</div>

									{#if pl.items.length > 0}
										<div class="divide-y divide-edge rounded-lg border border-edge bg-surface overflow-hidden">
											{#each pl.items as item, idx}
												<div class="flex items-center justify-between gap-2 px-3 py-2 text-xs">
													<div class="flex items-center gap-2.5 min-w-0">
														<span class="font-mono text-ink-muted w-4">{idx + 1}.</span>
														<div class="min-w-0">
															<div class="font-semibold text-ink truncate {!item.available ? 'opacity-60 line-through' : ''}">{item.title}</div>
															<div class="text-[11px] text-ink-muted truncate">{item.subtitle}</div>
														</div>
													</div>
													<div class="flex items-center gap-1 shrink-0">
														{#if !item.available}
															<Badge variant="warning" size="sm">Missing</Badge>
														{:else}
															<button
																type="button"
																class="px-2 py-1 rounded bg-accent/15 text-accent font-semibold hover:bg-accent hover:text-accent-ink transition-colors"
																onclick={() => startPlaylistPlayback(pl, idx)}
															>
																Play
															</button>
														{/if}
														<button
															type="button"
															disabled={idx === 0}
															class="p-1 rounded text-ink-muted hover:text-ink disabled:opacity-30"
															aria-label="Move {item.title} up"
															onclick={() => { void mediaStore.movePlaylistItem(pl.id, idx, idx - 1); }}
														>↑</button>
														<button
															type="button"
															disabled={idx === pl.items.length - 1}
															class="p-1 rounded text-ink-muted hover:text-ink disabled:opacity-30"
															aria-label="Move {item.title} down"
															onclick={() => { void mediaStore.movePlaylistItem(pl.id, idx, idx + 1); }}
														>↓</button>
														<button
															type="button"
															class="p-1 rounded text-rose-400 hover:text-rose-300"
															aria-label="Remove {item.title} from playlist"
															onclick={() => { void mediaStore.removeFromPlaylist(pl.id, item.item_id); }}
														>×</button>
													</div>
												</div>
											{/each}
										</div>
									{/if}
								</div>
							{/each}
						</div>
					{/if}
				</section>

				<!-- Curated Collections -->
				<section class="bg-surface border border-edge rounded-2xl p-4 sm:p-5 space-y-4">
					<div class="flex flex-wrap items-center justify-between gap-2">
						<div>
							<h3 class="text-base font-bold text-ink">Collections</h3>
							<p class="text-xs text-ink-muted">Group franchises, directors, or themes cleanly per profile.</p>
						</div>
						<form
							class="flex items-center gap-2"
							onsubmit={(e) => {
								e.preventDefault();
								const name = newCollectionTitle.trim();
								if (!name) return;
								newCollectionTitle = '';
								void mediaStore.createCollection(name);
							}}
						>
							<input
								type="text"
								aria-label="New collection title"
								bind:value={newCollectionTitle}
								placeholder="New collection name..."
								class="px-3 py-1.5 bg-surface-elevated border border-edge rounded-xl text-xs text-ink placeholder-ink-muted focus:outline-none focus:border-accent w-44"
							/>
							<Button type="submit" size="sm" variant="primary">Create</Button>
						</form>
					</div>

					{#if mediaStore.collections.length === 0}
						<div class="text-center py-10 border border-dashed border-edge rounded-xl text-xs text-ink-muted">
							No collections yet. Create one above or group items via <strong>+ Playlist / Collection</strong>.
						</div>
					{:else}
						<div class="space-y-4">
							{#each mediaStore.collections as col}
								<div class="rounded-xl border border-edge bg-surface-inset p-3.5 space-y-2.5">
									<div class="flex items-center justify-between gap-2">
										<div class="flex items-center gap-2 min-w-0">
											<h4 class="text-sm font-bold text-ink truncate">{col.name}</h4>
											<Badge variant="neutral" size="sm">{col.item_count} item(s)</Badge>
										</div>
										<Button size="sm" variant="ghost" onclick={() => { void mediaStore.deleteCollection(col.id); }}>
											Delete
										</Button>
									</div>
									{#if col.items.length > 0}
										<div class="flex flex-wrap gap-2">
											{#each col.items as item}
												<span class="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg bg-surface border border-edge text-xs">
													<button
														type="button"
														class="font-medium text-ink hover:text-accent"
														onclick={() => {
															if (item.available) handlePlay(item.media_id, item.version_id ?? undefined, item.title, item.subtitle);
														}}
													>{item.title}</button>
													<button
														type="button"
														class="text-ink-muted hover:text-rose-400"
														aria-label="Remove {item.title} from collection"
														onclick={() => { void mediaStore.removeFromCollection(col.id, item.media_id); }}
													>×</button>
												</span>
											{/each}
										</div>
									{/if}
								</div>
							{/each}
						</div>
					{/if}
				</section>
			</div>

		<!-- Music Tracks Table View -->
		{:else if mediaStore.activeDomain === 'music'}
			{#if mediaStore.filteredTracks.length > 0}
				<div class="bg-surface border border-edge rounded-xl overflow-hidden">
					<div class="overflow-x-auto">
						<table class="w-full text-left text-xs">
							<thead class="bg-surface-inset text-ink-muted font-semibold uppercase tracking-wider border-b border-edge">
								<tr>
									<th class="hidden sm:table-cell py-3 px-4 w-12 text-center">#</th>
									<th class="py-3 px-3 sm:px-4">Title</th>
									<th class="hidden sm:table-cell py-3 px-4">Artist</th>
									<th class="hidden md:table-cell py-3 px-4">Album</th>
									<th class="py-3 px-3 sm:px-4 w-20 sm:w-24 text-right">Duration</th>
									<th class="py-3 px-3 sm:px-4 w-14 sm:w-16 text-center">Play</th>
								</tr>
							</thead>
							<tbody class="divide-y divide-edge">
								{#each mediaStore.filteredTracks as track, idx}
									<tr class="hover:bg-surface-elevated transition-colors group">
										<td class="hidden sm:table-cell py-3 px-4 text-center text-ink-muted font-mono">{track.track_number || idx + 1}</td>
										<td class="py-3 px-3 sm:px-4 font-medium text-ink group-hover:text-accent max-w-[180px] sm:max-w-none truncate">{track.title}</td>
										<td class="hidden sm:table-cell py-3 px-4 text-ink-muted">{track.artist}</td>
										<td class="hidden md:table-cell py-3 px-4 text-ink-muted">{track.album}</td>
										<td class="py-3 px-3 sm:px-4 text-right text-ink-muted font-mono whitespace-nowrap">{mediaStore.formatDuration(track.duration_secs)}</td>
										<td class="py-3 px-3 sm:px-4 text-center">
											<div class="inline-flex items-center gap-1">
												<button
													type="button"
													class="p-1.5 rounded-full text-ink-muted hover:text-accent-ink hover:bg-accent transition-colors"
													onclick={() => audioStore.playTrack(track, mediaStore.filteredTracks)}
													aria-label="Play {track.title}"
												>
													<svg class="w-4 h-4 fill-current ml-0.5" viewBox="0 0 24 24">
														<path d="M8 5v14l11-7z" />
													</svg>
												</button>
												<button
													type="button"
													class="px-2 py-1 rounded-lg border border-edge text-[11px] font-medium text-ink-muted hover:text-ink hover:bg-surface-inset transition-colors"
													onclick={() => mediaStore.openAddToListModal(track.id, 'track', track.title)}
													aria-label="Add {track.title} to playlist"
												>
													+ List
												</button>
											</div>
										</td>
									</tr>
								{/each}
							</tbody>
						</table>
					</div>
				</div>
			{:else}
				<div class="text-center py-16 bg-surface/60 rounded-2xl border border-edge p-8">
					<svg class="w-12 h-12 text-ink-muted mx-auto mb-3" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M9 19V6l12-3v13M9 19c0 1.105-1.343 2-3 2s-3-.895-3-2 1.343-2 3-2 3 .895 3 2zm12-3c0 1.105-1.343 2-3 2s-3-.895-3-2 1.343-2 3-2 3 .895 3 2zM9 10l12-3" />
					</svg>
					<h3 class="text-base font-semibold text-ink">No music tracks found</h3>
					<p class="text-xs text-ink-muted max-w-sm mx-auto mt-1 mb-4">
						{mediaStore.searchQuery ? 'No tracks matched your query.' : 'Run a library scan on your music directories.'}
					</p>
					{#if !mediaStore.searchQuery}
						<div class="flex items-center justify-center gap-3">
							<Button variant="primary" size="sm" onclick={() => mediaStore.openScannerModal()}>
								Scan Library Now
							</Button>
							<Button variant="outline" size="sm" onclick={() => (window.location.hash = '#storage')}>
								Onboard Storage Roots
							</Button>
						</div>
					{/if}
				</div>
			{/if}

		<!-- Photos Timeline, Clustered Geo Map, Albums, Batch Ops & Slideshow -->
		{:else if mediaStore.activeDomain === 'photos'}
			<div class="flex flex-wrap items-center justify-between gap-2 pb-1">
				<div
					class="inline-flex items-center rounded-xl bg-surface-elevated border border-edge p-1 gap-1"
					role="tablist"
					aria-label="Photo gallery view mode"
				>
					<button
						type="button"
						role="tab"
						aria-selected={mediaStore.photoViewMode === 'timeline'}
						onclick={() => (mediaStore.photoViewMode = 'timeline')}
						data-testid="photo-view-timeline-btn"
						class="px-3 py-1 rounded-lg text-xs font-semibold transition-colors {mediaStore.photoViewMode === 'timeline'
							? 'bg-accent text-accent-ink'
							: 'text-ink-muted hover:text-ink'}"
					>
						Timeline ({mediaStore.filteredPhotos.length})
					</button>
					<button
						type="button"
						role="tab"
						aria-selected={mediaStore.photoViewMode === 'map'}
						onclick={() => {
							mediaStore.photoViewMode = 'map';
							void mediaStore.loadPhotoViews();
						}}
						data-testid="photo-view-map-btn"
						class="px-3 py-1 rounded-lg text-xs font-semibold transition-colors {mediaStore.photoViewMode === 'map'
							? 'bg-accent text-accent-ink'
							: 'text-ink-muted hover:text-ink'}"
					>
						Map ({mediaStore.photoMapPins.length})
					</button>
					<button
						type="button"
						role="tab"
						aria-selected={mediaStore.photoViewMode === 'albums'}
						onclick={() => {
							mediaStore.photoViewMode = 'albums';
							void mediaStore.loadPhotoAlbums();
						}}
						data-testid="photo-view-albums-btn"
						class="px-3 py-1 rounded-lg text-xs font-semibold transition-colors {mediaStore.photoViewMode === 'albums'
							? 'bg-accent text-accent-ink'
							: 'text-ink-muted hover:text-ink'}"
					>
						Albums ({mediaStore.photoAlbums.length})
					</button>
					<button
						type="button"
						role="tab"
						aria-selected={mediaStore.photoViewMode === 'people'}
						onclick={() => {
							mediaStore.photoViewMode = 'people';
							void mediaStore.loadAiWorkspace();
						}}
						data-testid="photo-view-people-btn"
						class="px-3 py-1 rounded-lg text-xs font-semibold transition-colors {mediaStore.photoViewMode === 'people'
							? 'bg-accent text-accent-ink'
							: 'text-ink-muted hover:text-ink'}"
					>
						People &amp; AI
					</button>
				</div>

				<div class="flex flex-wrap items-center gap-2">
					{#if mediaStore.filteredPhotos.length > 0}
						<Button
							variant="outline"
							size="sm"
							onclick={() => mediaStore.openSlideshow(mediaStore.filteredPhotos, 0)}
							data-testid="photo-slideshow-btn"
						>
							Slideshow
						</Button>
						<Button
							variant={mediaStore.photoSelectMode ? 'primary' : 'outline'}
							size="sm"
							onclick={() => mediaStore.togglePhotoSelectMode()}
							data-testid="photo-select-toggle-btn"
						>
							{mediaStore.photoSelectMode ? `Selecting (${mediaStore.selectedPhotoIds.length})` : 'Select Photos'}
						</Button>
					{/if}
				</div>
			</div>

			{#if mediaStore.photoSelectMode || mediaStore.selectedPhotoIds.length > 0}
				<div
					class="p-3 rounded-2xl bg-surface-elevated border border-accent/40 flex flex-wrap items-center gap-2.5 text-xs shadow-lg"
					data-testid="photo-batch-bar"
				>
					<span class="font-semibold text-ink px-1">
						{mediaStore.selectedPhotoIds.length} selected
					</span>
					<Button variant="ghost" size="sm" onclick={() => mediaStore.selectAllVisiblePhotos()}>
						Select All ({mediaStore.filteredPhotos.length})
					</Button>
					{#if mediaStore.selectedPhotoIds.length > 0}
						<Button
							variant="primary"
							size="sm"
							onclick={() => void mediaStore.downloadPhotoBatchZip(mediaStore.selectedPhotoIds)}
							data-testid="batch-download-zip-btn"
						>
							Download ZIP
						</Button>
						<Button
							variant="outline"
							size="sm"
							onclick={() => mediaStore.openSlideshow(selectedPhotosList, 0)}
						>
							Slideshow Selected
						</Button>

						{#if mediaStore.photoAlbums.length > 0}
							<div class="flex items-center gap-1">
								<select
									bind:value={batchTargetAlbumId}
									aria-label="Choose album for batch add"
									class="px-2 py-1 rounded-lg bg-surface border border-edge text-ink"
								>
									<option value="">Pick album...</option>
									{#each mediaStore.photoAlbums as alb}
										<option value={alb.id}>{alb.name}</option>
									{/each}
								</select>
								<Button
									variant="outline"
									size="sm"
									disabled={!batchTargetAlbumId}
									onclick={() => {
										if (batchTargetAlbumId) {
											void mediaStore.addPhotosToAlbum(batchTargetAlbumId, mediaStore.selectedPhotoIds);
										}
									}}
									data-testid="batch-add-to-album-btn"
								>
									+ Album
								</Button>
							</div>
						{/if}

						<form
							onsubmit={(e) => {
								e.preventDefault();
								if (batchTagInput.trim()) {
									void mediaStore.batchTagSelectedPhotos(batchTagInput).then((ok) => {
										if (ok) batchTagInput = '';
									});
								}
							}}
							class="flex items-center gap-1"
						>
							<input
								type="text"
								bind:value={batchTagInput}
								placeholder="Batch tag..."
								aria-label="Batch tag name"
								class="w-28 px-2 py-1 rounded-lg bg-surface border border-edge text-ink placeholder:text-ink-muted"
							/>
							<Button type="submit" variant="outline" size="sm">Tag</Button>
						</form>

						<Button
							variant="danger"
							size="sm"
							disabled={hasReadOnlyInSelection}
							title={hasReadOnlyInSelection ? 'Read-only storage root selected — delete blocked' : 'Delete selected photos from disk'}
							onclick={() => void mediaStore.batchDeleteSelectedPhotos()}
							data-testid="batch-delete-photos-btn"
						>
							{hasReadOnlyInSelection ? 'Delete Blocked (Read-Only)' : 'Delete Selected'}
						</Button>
					{/if}
					<Button variant="ghost" size="sm" onclick={() => mediaStore.clearPhotoSelection()}>
						Cancel
					</Button>
				</div>
			{/if}

			{#if mediaStore.photoViewMode === 'map'}
				<PhotoMapView
					pins={mediaStore.photoMapPins}
					focusedPhotoId={mediaStore.focusedMapPhotoId}
					onSelectPhotoById={(photoId) => {
						const match = mediaStore.photos.find((p) => p.id === photoId) ?? null;
						if (match) mediaStore.selectPhoto(match);
					}}
				/>
			{:else if mediaStore.photoViewMode === 'people'}
				<PhotoPeopleAiView />
			{:else if mediaStore.photoViewMode === 'albums'}
				<div class="space-y-4" data-testid="photo-albums-view">
					{#if activePhotoAlbum}
						<div class="flex flex-wrap items-center justify-between gap-2 p-3 rounded-2xl bg-surface-elevated border border-edge">
							<div>
								<button
									type="button"
									onclick={() => (mediaStore.activeAlbumId = null)}
									class="text-xs text-accent hover:underline font-medium"
								>
									← Back to All Albums
								</button>
								<h3 class="text-base font-bold text-ink mt-0.5">{activePhotoAlbum.name}</h3>
								<p class="text-xs text-ink-muted">
									{activePhotoAlbum.photo_count} photo{activePhotoAlbum.photo_count === 1 ? '' : 's'}
									{#if activePhotoAlbum.description} · {activePhotoAlbum.description}{/if}
								</p>
							</div>
							<div class="flex flex-wrap items-center gap-2">
								{#if activePhotoAlbum.photos.length > 0}
									<Button
										variant="primary"
										size="sm"
										onclick={() => mediaStore.openSlideshow(activePhotoAlbum.photos, 0)}
										data-testid="album-slideshow-btn"
									>
										Play Slideshow
									</Button>
									<Button
										variant="outline"
										size="sm"
										onclick={() =>
											void mediaStore.downloadPhotoBatchZip(
												activePhotoAlbum.photos.map((p) => p.id),
												activePhotoAlbum.name.toLowerCase().replace(/[^a-z0-9]+/g, '-') || 'album'
											)}
										data-testid="album-download-zip-btn"
									>
										Download ZIP
									</Button>
								{/if}
								<Button
									variant="danger"
									size="sm"
									onclick={() => void mediaStore.deletePhotoAlbum(activePhotoAlbum.id)}
								>
									Delete Album
								</Button>
							</div>
						</div>

						{#if activePhotoAlbum.photos.length > 0}
							<div class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-3">
								{#each activePhotoAlbum.photos as photo, idx (photo.id)}
									<div class="group relative rounded-xl overflow-hidden border border-edge bg-surface aspect-square">
										<button
											type="button"
											onclick={() => mediaStore.selectPhoto(photo)}
											class="w-full h-full text-left"
											aria-label="Open {photo.title}"
										>
											<img
												src={mediaApi.getPhotoThumbnailUrl(photo.id, 320)}
												alt={photo.title}
												class="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300"
											/>
										</button>
										<div class="absolute inset-x-0 bottom-0 p-2 bg-gradient-to-t from-black/85 to-transparent flex items-center justify-between gap-1">
											<span class="text-[11px] text-white truncate">{idx + 1}. {photo.title}</span>
											<button
												type="button"
												onclick={() => void mediaStore.removePhotoFromAlbum(activePhotoAlbum.id, photo.id)}
												class="text-[10px] px-1.5 py-0.5 rounded bg-black/70 text-red-300 hover:bg-red-600 hover:text-white"
											>
												Remove
											</button>
										</div>
									</div>
								{/each}
							</div>
						{:else}
							<div class="p-8 text-center rounded-2xl border border-edge bg-surface/60 text-xs text-ink-muted">
								No photos in this album yet. Use "Select Photos" on Timeline to add photos.
							</div>
						{/if}
					{:else}
						<form
							onsubmit={(e) => {
								e.preventDefault();
								if (newAlbumName.trim()) {
									void mediaStore
										.createPhotoAlbum(newAlbumName.trim(), newAlbumDesc.trim(), mediaStore.selectedPhotoIds)
										.then((res) => {
											if (res) {
												newAlbumName = '';
												newAlbumDesc = '';
											}
										});
								}
							}}
							class="p-3 rounded-2xl bg-surface-elevated border border-edge flex flex-wrap items-center gap-2"
						>
							<input
								type="text"
								bind:value={newAlbumName}
								placeholder="New album name..."
								aria-label="New photo album name"
								data-testid="new-album-name-input"
								class="flex-1 min-w-[180px] px-3 py-1.5 rounded-xl bg-surface border border-edge text-xs text-ink placeholder:text-ink-muted"
							/>
							<input
								type="text"
								bind:value={newAlbumDesc}
								placeholder="Optional description..."
								aria-label="New photo album description"
								class="flex-1 min-w-[180px] px-3 py-1.5 rounded-xl bg-surface border border-edge text-xs text-ink placeholder:text-ink-muted"
							/>
							<Button type="submit" variant="primary" size="sm" data-testid="create-album-btn">
								Create Album
							</Button>
						</form>

						{#if mediaStore.photoAlbums.length > 0}
							<div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-4">
								{#each mediaStore.photoAlbums as alb (alb.id)}
									<div
										class="rounded-2xl border border-edge bg-surface-elevated overflow-hidden flex flex-col"
										data-testid="photo-album-card"
									>
										<button
											type="button"
											onclick={() => (mediaStore.activeAlbumId = alb.id)}
											class="h-44 w-full bg-surface-inset relative overflow-hidden text-left group"
										>
											{#if alb.cover_photo_id}
												<img
													src={mediaApi.getPhotoThumbnailUrl(alb.cover_photo_id, 320)}
													alt={alb.name}
													class="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300"
												/>
											{:else}
												<div class="w-full h-full flex items-center justify-center text-xs text-ink-muted">
													Empty Album
												</div>
											{/if}
											<span class="absolute top-2 right-2 px-2 py-0.5 rounded-full bg-black/75 text-white text-[11px] font-semibold">
												{alb.photo_count} photos
											</span>
										</button>
										<div class="p-3 flex items-center justify-between gap-2">
											<div class="min-w-0">
												<h4 class="text-sm font-bold text-ink truncate">{alb.name}</h4>
												{#if alb.description}
													<p class="text-[11px] text-ink-muted truncate">{alb.description}</p>
												{/if}
											</div>
											<div class="flex items-center gap-1.5 shrink-0">
												<Button variant="outline" size="sm" onclick={() => (mediaStore.activeAlbumId = alb.id)}>
													Open
												</Button>
												<Button
													variant="ghost"
													size="sm"
													onclick={() => void mediaStore.deletePhotoAlbum(alb.id)}
												>
													Delete
												</Button>
											</div>
										</div>
									</div>
								{/each}
							</div>
						{:else}
							<div class="p-10 text-center rounded-2xl border border-edge bg-surface/60 text-xs text-ink-muted">
								No photo albums created yet. Create an album above to organize trips and events.
							</div>
						{/if}
					{/if}
				</div>
			{:else if mediaStore.filteredPhotos.length > 0}
				<PhotoTimeline
					photos={mediaStore.filteredPhotos}
					selectionMode={mediaStore.photoSelectMode}
					selectedIds={mediaStore.selectedPhotoIds}
					onSelectPhoto={(photo) => mediaStore.selectPhoto(photo)}
					onToggleSelect={(photoId) => mediaStore.togglePhotoSelection(photoId)}
				/>
			{:else}
				<div class="text-center py-16 bg-surface/60 rounded-2xl border border-edge p-8">
					<svg class="w-12 h-12 text-ink-muted mx-auto mb-3" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M4 16l4.586-4.586a2 2 0 012.828 0L16 16m-2-2l1.586-1.586a2 2 0 012.828 0L20 14m-6-6h.01M6 20h12a2 2 0 002-2V6a2 2 0 00-2-2H6a2 2 0 00-2 2v12a2 2 0 002 2z" />
					</svg>
					<h3 class="text-base font-semibold text-ink">No photos found</h3>
					<p class="text-xs text-ink-muted max-w-sm mx-auto mt-1 mb-4">
						{mediaStore.searchQuery ? 'No photos matched your query.' : 'Run a library scan on your photo albums.'}
					</p>
					{#if !mediaStore.searchQuery}
						<div class="flex items-center justify-center gap-3">
							<Button variant="primary" size="sm" onclick={() => mediaStore.openScannerModal()}>
								Scan Library Now
							</Button>
							<Button variant="outline" size="sm" onclick={() => (window.location.hash = '#storage')}>
								Onboard Storage Roots
							</Button>
						</div>
					{/if}
				</div>
			{/if}
		{/if}
		</div>
	{/if}
</div>

<!-- Scanner Modal -->
<MediaScannerModal
	isOpen={mediaStore.isScannerModalOpen}
	onClose={() => mediaStore.closeScannerModal()}
/>

<!-- Movie, Series & Photo Detail Modals -->
<MediaDetailsModal onPlayMedia={handlePlay} />

{#if mediaStore.isSlideshowOpen && mediaStore.slideshowPhotos.length > 0}
	<PhotoSlideshowModal
		photos={mediaStore.slideshowPhotos}
		startIndex={mediaStore.slideshowStartIndex}
		onClose={() => mediaStore.closeSlideshow()}
	/>
{/if}

{#if mediaStore.editingPhoto}
	<PhotoEditorModal
		photo={mediaStore.editingPhoto}
		onClose={() => mediaStore.closePhotoEditor()}
	/>
{/if}
