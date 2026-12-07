<script lang="ts">
	import { onMount } from 'svelte';
	import { auth } from '../../stores/auth.svelte';
	import { mediaStore } from '../../stores/media.svelte';
	import { mediaApi } from '../../api/media';
	import PosterCard from './PosterCard.svelte';
	import MediaScannerModal from './MediaScannerModal.svelte';
	import { castStore } from '../../stores/casting.svelte';
	import Button from '../Button.svelte';
	import Badge from '../Badge.svelte';
	import type { Movie, Series } from '../../types/media';

	interface Props {
		onPlayMedia?: (mediaId: string, versionId?: string, title?: string, subtitle?: string) => void;
	}

	let { onPlayMedia }: Props = $props();

	let lastAuthLoaded = false;

	onMount(() => {
		if (auth.isAuthenticated) {
			lastAuthLoaded = true;
			void mediaStore.loadDashboard();
		}
	});

	$effect(() => {
		if (auth.isAuthenticated && !lastAuthLoaded) {
			lastAuthLoaded = true;
			void mediaStore.loadDashboard();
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

<div class="space-y-8 animate-fade-in pb-12">
	<!-- Top Bar: Domains, Filters, and Actions -->
	<div class="flex flex-col md:flex-row md:items-center justify-between gap-4 bg-surface/90 border border-edge rounded-2xl p-4 backdrop-blur-md">
		<!-- Domain Navigation Tabs -->
		<div class="flex items-center space-x-1.5 overflow-x-auto pb-1 md:pb-0" role="tablist">
			<button
				type="button"
				role="tab"
				aria-selected={mediaStore.activeDomain === 'movies'}
				class="px-4 py-2 rounded-xl text-xs font-semibold transition-all duration-200 {mediaStore.activeDomain === 'movies' ? 'bg-accent text-accent-ink shadow-sm' : 'text-ink-muted hover:text-ink hover:bg-surface-elevated'}"
				onclick={() => { mediaStore.activeDomain = 'movies'; }}
			>
				Movies ({mediaStore.movies.length})
			</button>
			<button
				type="button"
				role="tab"
				aria-selected={mediaStore.activeDomain === 'series'}
				class="px-4 py-2 rounded-xl text-xs font-semibold transition-all duration-200 whitespace-nowrap shrink-0 {mediaStore.activeDomain === 'series' ? 'bg-accent text-accent-ink shadow-sm' : 'text-ink-muted hover:text-ink hover:bg-surface-elevated'}"
				onclick={() => { mediaStore.activeDomain = 'series'; void mediaStore.loadSeries(); }}
			>
				TV Series ({mediaStore.series.length})
			</button>
			<button
				type="button"
				role="tab"
				aria-selected={mediaStore.activeDomain === 'episodes'}
				class="px-4 py-2 rounded-xl text-xs font-semibold transition-all duration-200 whitespace-nowrap shrink-0 {mediaStore.activeDomain === 'episodes' ? 'bg-accent text-accent-ink shadow-sm' : 'text-ink-muted hover:text-ink hover:bg-surface-elevated'}"
				onclick={() => { mediaStore.activeDomain = 'episodes'; void mediaStore.loadSeries(); }}
			>
				Episodes &amp; Videos ({mediaStore.filteredEpisodes.length})
			</button>
			<button
				type="button"
				role="tab"
				aria-selected={mediaStore.activeDomain === 'music'}
				class="px-4 py-2 rounded-xl text-xs font-semibold transition-all duration-200 {mediaStore.activeDomain === 'music' ? 'bg-accent text-accent-ink shadow-sm' : 'text-ink-muted hover:text-ink hover:bg-surface-elevated'}"
				onclick={() => { mediaStore.activeDomain = 'music'; void mediaStore.loadTracks(); }}
			>
				Music ({mediaStore.tracks.length})
			</button>
			<button
				type="button"
				role="tab"
				aria-selected={mediaStore.activeDomain === 'photos'}
				class="px-4 py-2 rounded-xl text-xs font-semibold transition-all duration-200 {mediaStore.activeDomain === 'photos' ? 'bg-accent text-accent-ink shadow-sm' : 'text-ink-muted hover:text-ink hover:bg-surface-elevated'}"
				onclick={() => { mediaStore.activeDomain = 'photos'; void mediaStore.loadPhotos(); }}
			>
				Photos ({mediaStore.photos.length})
			</button>
		</div>

		<!-- Search, Genre Filter & Scanner Button -->
		<div class="flex flex-wrap items-center gap-2 sm:gap-2.5 w-full md:w-auto">
			<!-- Search Input -->
			<div class="relative flex-1 min-w-[140px] md:w-56">
				<input
					type="text"
					bind:value={mediaStore.searchQuery}
					placeholder="Search catalog..."
					class="w-full pl-8 pr-3 py-1.5 bg-surface-elevated border border-edge rounded-xl text-xs text-ink placeholder-ink-muted focus:outline-none focus:border-accent"
				/>
				<svg class="w-3.5 h-3.5 text-ink-muted absolute left-2.5 top-2.5 pointer-events-none" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z" />
				</svg>
			</div>

			<!-- Genre Dropdown (Movies, Series & Episodes) -->
			{#if mediaStore.activeDomain === 'movies' || mediaStore.activeDomain === 'series' || mediaStore.activeDomain === 'episodes'}
				<select
					bind:value={mediaStore.selectedGenre}
					class="px-2.5 py-1.5 bg-surface-elevated border border-edge rounded-xl text-xs text-ink focus:outline-none focus:border-accent"
				>
					<option value="">All Genres</option>
					{#each mediaStore.allGenres as genre}
						<option value={genre}>{genre}</option>
					{/each}
				</select>
			{/if}

			<!-- Grid / List View Mode Switcher -->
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

			<!-- Scan Trigger -->
			<Button variant="secondary" size="sm" onclick={() => mediaStore.openScannerModal()}>
				<svg class="w-3.5 h-3.5 mr-1.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 4v5h.582m15.356 2A8.001 8.001 0 004.582 9m0 0H9m11 11v-5h-.581m0 0a8.003 8.003 0 01-15.357-2m15.357 2H15" />
				</svg>
				Scan
			</Button>
		</div>
	</div>

	<!-- Hero Spotlight Banner (Movies Domain when not searching) -->
	{#if mediaStore.activeDomain === 'movies' && !mediaStore.searchQuery && !mediaStore.selectedGenre && mediaStore.featuredItem}
		{@const hero = mediaStore.featuredItem}
		{@const heroArtwork = hero.backdrop_path || hero.poster_path || mediaApi.getThumbnailUrl(hero.id)}
		<div class="relative w-full rounded-3xl overflow-hidden bg-surface border border-edge shadow-2xl min-h-[210px] md:min-h-[250px] flex items-end p-5 md:p-8">
			<!-- Background Artwork / Backdrop -->
			<div class="absolute inset-0 z-0">
				<img
					src={heroArtwork}
					alt={hero.title}
					class="w-full h-full object-cover object-center opacity-45 scale-105"
				/>
				<div class="absolute inset-0 bg-gradient-to-t from-canvas via-canvas/80 to-transparent"></div>
				<div class="absolute inset-0 bg-gradient-to-r from-canvas via-canvas/75 to-transparent"></div>
			</div>

			<!-- Spotlight Content -->
			<div class="relative z-10 max-w-2xl space-y-3">
				<div class="flex items-center space-x-2">
					<Badge variant="info">Spotlight</Badge>
					{#if hero.content_rating}
						<span class="px-2 py-0.5 rounded text-[10px] font-bold bg-surface-elevated text-ink-secondary border border-edge">
							{hero.content_rating}
						</span>
					{/if}
					{#if hero.release_year}
						<span class="text-xs text-ink-muted font-medium">{hero.release_year}</span>
					{/if}
					{#if hero.duration_secs > 0}
						<span class="text-xs text-ink-muted">• {mediaStore.formatDuration(hero.duration_secs)}</span>
					{/if}
					{#if mediaStore.getResolutionBadge(hero.versions)}
						<span class="px-1.5 py-0.5 rounded text-[10px] font-bold bg-accent/15 text-accent border border-accent/35">
							{mediaStore.getResolutionBadge(hero.versions)}
						</span>
					{/if}
				</div>

				<h1 class="text-2xl md:text-4xl font-extrabold text-ink tracking-tight">
					{hero.title}
				</h1>

				{#if hero.tagline}
					<p class="text-xs md:text-sm font-medium text-accent italic">
						"{hero.tagline}"
					</p>
				{/if}

				{#if hero.overview}
					<p class="text-xs md:text-sm text-ink-secondary line-clamp-3 max-w-xl">
						{hero.overview}
					</p>
				{/if}

				<!-- Actions -->
				<div class="flex items-center space-x-3 pt-2">
					<Button
						variant="primary"
						size="md"
						onclick={() => handlePlay(hero.id, hero.versions[0]?.version_id)}
					>
						<svg class="w-4 h-4 mr-2 fill-current" viewBox="0 0 24 24">
							<path d="M8 5v14l11-7z" />
						</svg>
						Play Now
					</Button>
					<Button
						variant="secondary"
						size="md"
						onclick={() => mediaStore.selectMovie(hero)}
					>
						<svg class="w-4 h-4 mr-2" fill="none" stroke="currentColor" viewBox="0 0 24 24">
							<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M13 16h-1v-4h-1m1-4h.01M21 12a9 9 0 11-18 0 9 9 0 0118 0z" />
						</svg>
						Details
					</Button>
				</div>
			</div>
		</div>
	{/if}

	<!-- Continue Watching Horizontal Strip (FR-MED-007) -->
	{#if mediaStore.continueWatching.length > 0 && !mediaStore.searchQuery}
		<div class="space-y-3">
			<div class="flex items-center justify-between">
				<h2 class="text-base font-bold text-ink flex items-center space-x-2">
					<svg class="w-4 h-4 text-accent" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M14.752 11.168l-3.197-2.132A1 1 0 0010 9.87v4.263a1 1 0 001.555.832l3.197-2.132a1 1 0 000-1.664z" />
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M21 12a9 9 0 11-18 0 9 9 0 0118 0z" />
					</svg>
					<span>Continue Watching</span>
				</h2>
				<span class="text-xs text-ink-muted">{mediaStore.continueWatching.length} in progress</span>
			</div>

			<div class="flex space-x-4 overflow-x-auto pb-3 pt-1">
				{#each mediaStore.continueWatching as item}
					{@const meta = resolveMediaMetadata(item.media_id)}
					<div class="w-56 flex-shrink-0">
						<PosterCard
							title={meta.title}
							subtitle="{meta.subtitle ? `${meta.subtitle} • ` : ''}{Math.round(item.progress_ratio * 100)}% • {mediaStore.formatDuration(Math.max(0, item.duration_secs - item.position_secs))} left"
							posterPath={mediaApi.getThumbnailUrl(item.media_id)}
							aspectClass="aspect-video"
							progressRatio={item.progress_ratio}
							onPlay={() => handlePlay(item.media_id, meta.versionId, meta.title, meta.subtitle)}
							onClick={() => handlePlay(item.media_id, meta.versionId, meta.title, meta.subtitle)}
						/>
					</div>
				{/each}
			</div>
		</div>
	{/if}

	<!-- Next Up Episodic Queue (FR-MED-008) -->
	{#if mediaStore.nextUp.length > 0 && !mediaStore.searchQuery}
		<div class="space-y-3">
			<div class="flex items-center justify-between">
				<h2 class="text-base font-bold text-ink flex items-center space-x-2">
					<svg class="w-4 h-4 text-accent" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M9 5l7 7-7 7" />
					</svg>
					<span>Next Up</span>
				</h2>
				<span class="text-xs text-ink-muted">{mediaStore.nextUp.length} episodes</span>
			</div>

			<div class="grid grid-cols-1 sm:grid-cols-2 md:grid-cols-3 lg:grid-cols-4 gap-4">
				{#each mediaStore.nextUp as ep}
					<div
						class="group relative bg-surface border border-edge hover:border-accent/50 rounded-xl overflow-hidden cursor-pointer transition-all duration-300"
						role="button"
						tabindex="0"
						onclick={() => handlePlay(ep.id, ep.versions[0]?.version_id)}
						onkeydown={(e) => { if (e.key === 'Enter') handlePlay(ep.id, ep.versions[0]?.version_id); }}
					>
						<div class="relative aspect-video bg-surface-inset overflow-hidden">
							<img
								src={mediaApi.getThumbnailUrl(ep.id)}
								alt={ep.title}
								class="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300"
								loading="lazy"
							/>
							<div class="absolute inset-0 bg-gradient-to-t from-black/75 via-transparent to-transparent"></div>
							<span class="absolute bottom-2 left-2 text-[10px] font-bold text-white bg-black/70 px-2 py-0.5 rounded">
								S{ep.season_number} • E{ep.episode_number} · {mediaStore.formatDuration(ep.duration_secs)}
							</span>
						</div>
						<div class="p-3 flex items-center justify-between gap-2">
							<div class="min-w-0">
								<h3 class="text-sm font-semibold text-ink group-hover:text-accent transition-colors line-clamp-1">
									{ep.title}
								</h3>
								{#if ep.overview}
									<p class="text-xs text-ink-muted line-clamp-1 mt-0.5">{ep.overview}</p>
								{/if}
							</div>
							<div class="w-8 h-8 rounded-full bg-accent/15 text-accent group-hover:bg-accent group-hover:text-accent-ink flex items-center justify-center transition-colors shrink-0">
								<svg class="w-4 h-4 ml-0.5 fill-current" viewBox="0 0 24 24">
									<path d="M8 5v14l11-7z" />
								</svg>
							</div>
						</div>
					</div>
				{/each}
			</div>
		</div>
	{/if}

	<!-- Active Domain Catalog View -->
	<div class="space-y-4">
		<div class="flex items-center justify-between border-b border-edge pb-2">
			<h2 class="text-lg font-bold text-ink capitalize">
				{mediaStore.activeDomain === 'series'
					? 'TV Shows & Episodes'
					: mediaStore.activeDomain === 'episodes'
						? 'All Episodes & Videos'
						: mediaStore.activeDomain}
			</h2>
			<span class="text-xs text-ink-muted">
				{#if mediaStore.activeDomain === 'movies'}
					Showing {mediaStore.filteredMovies.length} movies
				{:else if mediaStore.activeDomain === 'series'}
					Showing {mediaStore.filteredSeries.length} series · {mediaStore.filteredEpisodes.length} episodes
				{:else if mediaStore.activeDomain === 'episodes'}
					Showing {mediaStore.filteredEpisodes.length} episodes &amp; videos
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
										src={movie.poster_path || mediaApi.getThumbnailUrl(movie.id)}
										alt={movie.title}
										class="w-24 h-14 object-cover rounded-xl bg-surface-inset border border-edge shrink-0"
										loading="lazy"
									/>
									<div class="min-w-0">
										<div class="text-sm font-bold text-ink truncate">{movie.title}</div>
										<div class="text-xs text-ink-muted flex flex-wrap items-center gap-1.5 mt-0.5">
											{#if movie.release_year}<span>{movie.release_year}</span>{/if}
											{#if movie.duration_secs}<span>• {mediaStore.formatDuration(movie.duration_secs)}</span>{/if}
											{#if v}<span class="font-mono text-accent font-semibold">• {v.resolution} {v.video_codec}</span>{/if}
										</div>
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
								posterPath={movie.poster_path || mediaApi.getThumbnailUrl(movie.id)}
								aspectClass={movie.poster_path ? 'aspect-[2/3]' : 'aspect-video'}
								resolutionBadge={mediaStore.getResolutionBadge(movie.versions)}
								progressRatio={mediaStore.getProgressRatio(movie.id)}
								isCompleted={mediaStore.isCompleted(movie.id)}
								communityRating={movie.community_rating}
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
						<PosterCard
							title={show.title}
							subtitle="{show.first_aired_year ? `${show.first_aired_year} • ` : ''}{show.seasons.length} Season{show.seasons.length !== 1 ? 's' : ''} · {epTotal} Ep"
							posterPath={show.poster_path || mediaApi.getThumbnailUrl(show.id)}
							aspectClass={show.poster_path ? 'aspect-[2/3]' : 'aspect-video'}
							communityRating={show.community_rating}
							onPlay={() => {
								const firstEp = show.seasons[0]?.episodes[0];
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
											<button
												type="button"
												class="p-1.5 rounded-full text-ink-muted hover:text-accent-ink hover:bg-accent transition-colors"
												onclick={() => handlePlay(track.id)}
												aria-label="Play {track.title}"
											>
												<svg class="w-4 h-4 fill-current ml-0.5" viewBox="0 0 24 24">
													<path d="M8 5v14l11-7z" />
												</svg>
											</button>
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

		<!-- Photos Grid View -->
		{:else if mediaStore.activeDomain === 'photos'}
			{#if mediaStore.filteredPhotos.length > 0}
				<div class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-4">
					{#each mediaStore.filteredPhotos as photo}
						<button
							type="button"
							onclick={() => mediaStore.selectPhoto(photo)}
							class="group relative rounded-xl overflow-hidden bg-surface border border-edge hover:border-accent/60 aspect-square text-left transition-all focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent"
							aria-label="Preview {photo.title}"
						>
							<img
								src={mediaApi.getPhotoUrl(photo.id)}
								alt={photo.title}
								class="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300"
								loading="lazy"
							/>
							<div class="absolute inset-x-0 bottom-0 p-2 bg-gradient-to-t from-black/85 via-black/40 to-transparent umh-video-theater">
								<div class="text-xs font-medium text-white truncate">{photo.title}</div>
								{#if photo.width && photo.height}
									<div class="text-[10px] text-slate-300">{photo.width} × {photo.height}</div>
								{/if}
							</div>
						</button>
					{/each}
				</div>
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
</div>

<!-- Scanner Modal -->
<MediaScannerModal
	isOpen={mediaStore.isScannerModalOpen}
	onClose={() => mediaStore.closeScannerModal()}
/>

<!-- Movie Details Modal -->
{#if mediaStore.selectedMovie}
	{@const m = mediaStore.selectedMovie}
	<div
		class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 backdrop-blur-sm animate-fade-in"
		role="dialog"
		aria-modal="true"
		aria-labelledby="movie-details-title"
	>
		<div class="relative w-full max-w-2xl bg-surface border border-edge rounded-2xl shadow-2xl p-4 sm:p-6 overflow-hidden max-h-[90dvh] overflow-y-auto">
			<div class="flex items-start justify-between pb-4 border-b border-edge">
				<div>
					<h2 id="movie-details-title" class="text-xl font-bold text-ink">{m.title}</h2>
					<div class="flex items-center space-x-2 text-xs text-ink-muted mt-1">
						{#if m.release_year}<span>{m.release_year}</span>{/if}
						{#if m.duration_secs}<span>• {mediaStore.formatDuration(m.duration_secs)}</span>{/if}
						{#if m.content_rating}<span class="px-1.5 py-0.2 bg-surface-elevated rounded font-semibold text-ink-secondary">{m.content_rating}</span>{/if}
					</div>
				</div>
				<button
					type="button"
					class="text-ink-muted hover:text-ink p-1.5 rounded-lg hover:bg-surface-elevated transition-colors"
					onclick={() => mediaStore.selectMovie(null)}
					aria-label="Close"
				>
					<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12" />
					</svg>
				</button>
			</div>

			<div class="py-4 space-y-4">
				{#if m.tagline}
					<p class="text-xs text-accent italic font-medium">"{m.tagline}"</p>
				{/if}

				{#if m.overview}
					<p class="text-sm text-ink-secondary leading-relaxed">{m.overview}</p>
				{/if}

				{#if m.genres && m.genres.length > 0}
					<div class="flex flex-wrap gap-1.5">
						{#each m.genres as g}
							<span class="px-2 py-0.5 rounded text-xs bg-surface-elevated text-ink-secondary border border-edge font-medium">{g}</span>
						{/each}
					</div>
				{/if}

				{#if m.versions && m.versions.length > 0}
					<div class="space-y-2">
						<span class="text-xs font-semibold text-ink-muted uppercase tracking-wider">Available Versions (FR-MED-005)</span>
						<div class="space-y-1.5">
							{#each m.versions as v}
								<div class="flex items-center justify-between p-2.5 rounded-lg bg-surface-inset border border-edge text-xs">
									<div class="flex items-center space-x-2">
										<span class="font-bold text-accent">{v.resolution}</span>
										<span class="text-ink-secondary font-mono">{v.video_codec}</span>
										{#if v.hdr && v.hdr !== 'Sdr' && v.hdr !== 'None'}
											<span class="px-1.5 py-0.2 bg-amber-500/20 text-amber-800 dark:text-amber-300 rounded font-semibold text-[10px]">{v.hdr}</span>
										{/if}
										<span class="text-ink-muted">({Math.round(v.bitrate_kbps / 1000)} Mbps)</span>
									</div>
									<Button
										variant="primary"
										size="sm"
										onclick={() => {
											mediaStore.selectMovie(null);
											handlePlay(m.id, v.version_id);
										}}
									>
										Play Version
									</Button>
								</div>
							{/each}
						</div>
					</div>
				{/if}
			</div>

			<div class="flex flex-wrap items-center justify-between gap-2 pt-4 border-t border-edge">
				<div class="flex items-center gap-2">
					{#if mediaStore.isCompleted(m.id)}
						<Button variant="secondary" size="sm" onclick={() => { void mediaStore.markUnplayed(m.id); }}>
							Mark Unplayed
						</Button>
					{:else}
						<Button variant="secondary" size="sm" onclick={() => { void mediaStore.markPlayed(m.id, m.duration_secs); }}>
							Mark Played
						</Button>
					{/if}
				</div>
				<Button variant="ghost" onclick={() => mediaStore.selectMovie(null)}>
					Close
				</Button>
			</div>
		</div>
	</div>
{/if}

<!-- Series Details Modal -->
{#if mediaStore.selectedSeries}
	{@const s = mediaStore.selectedSeries}
	<div
		class="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 backdrop-blur-sm animate-fade-in"
		role="dialog"
		aria-modal="true"
		aria-labelledby="series-details-title"
	>
		<div class="relative w-full max-w-2xl bg-surface border border-edge rounded-2xl shadow-2xl p-4 sm:p-6 overflow-hidden max-h-[90dvh] overflow-y-auto">
			<div class="flex items-start justify-between pb-4 border-b border-edge">
				<div>
					<h2 id="series-details-title" class="text-xl font-bold text-ink">{s.title}</h2>
					<div class="flex items-center space-x-2 text-xs text-ink-muted mt-1">
						{#if s.first_aired_year}<span>{s.first_aired_year}</span>{/if}
						{#if s.network}<span>• {s.network}</span>{/if}
						{#if s.status}<span class="px-1.5 py-0.2 bg-surface-elevated rounded font-semibold text-ink-secondary">{s.status}</span>{/if}
					</div>
				</div>
				<button
					type="button"
					class="text-ink-muted hover:text-ink p-1.5 rounded-lg hover:bg-surface-elevated transition-colors"
					onclick={() => mediaStore.selectSeries(null)}
					aria-label="Close"
				>
					<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12" />
					</svg>
				</button>
			</div>

			<div class="py-4 space-y-4">
				{#if s.overview}
					<p class="text-sm text-ink-secondary leading-relaxed">{s.overview}</p>
				{/if}

				<!-- Seasons & Episodes -->
				{#if s.seasons && s.seasons.length > 0}
					<div class="space-y-3">
						<span class="text-xs font-semibold text-ink-muted uppercase tracking-wider">Seasons & Episodes</span>
						{#each s.seasons as season}
							<div class="bg-surface-inset border border-edge rounded-xl p-3 space-y-2">
								<div class="font-bold text-xs text-accent uppercase tracking-wider">
									{season.title || `Season ${season.season_number}`} ({season.episodes.length} Episodes)
								</div>
								<div class="space-y-1">
									{#each season.episodes as ep}
										{@const epDone = mediaStore.isCompleted(ep.id)}
										{@const epVer = ep.versions[0]}
										<div class="flex items-center justify-between gap-2.5 p-2 rounded-lg hover:bg-surface-elevated transition-colors text-xs">
											<div class="flex items-center space-x-2.5 min-w-0 flex-1">
												<img
													src={mediaApi.getThumbnailUrl(ep.id)}
													alt={ep.title}
													class="w-16 h-10 object-cover rounded-md bg-surface border border-edge shrink-0"
													loading="lazy"
												/>
												<div class="min-w-0">
													<div class="flex items-center gap-1.5">
														<span class="text-ink-muted font-mono shrink-0">E{ep.episode_number}</span>
														<span class="text-ink font-medium truncate">{ep.title}</span>
														{#if epDone}
															<span class="px-1.5 py-0.5 rounded text-[10px] font-bold bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 border border-emerald-500/30 shrink-0">Played</span>
														{/if}
													</div>
													<div class="text-[11px] text-ink-muted">
														{mediaStore.formatDuration(ep.duration_secs)}
														{#if epVer} · {epVer.resolution} {epVer.video_codec}{/if}
													</div>
												</div>
											</div>
											<div class="flex items-center gap-1.5 shrink-0">
												<Button
													variant="ghost"
													size="sm"
													onclick={() => {
														if (epDone) void mediaStore.markUnplayed(ep.id);
														else void mediaStore.markPlayed(ep.id, ep.duration_secs);
													}}
												>
													{epDone ? 'Unplayed' : 'Mark Played'}
												</Button>
												<Button
													variant="ghost"
													size="sm"
													onclick={() => {
														mediaStore.selectSeries(null);
														handlePlay(ep.id, ep.versions[0]?.version_id);
													}}
												>
													Play
												</Button>
											</div>
										</div>
									{/each}
								</div>
							</div>
						{/each}
					</div>
				{/if}
			</div>

			<div class="flex items-center justify-end pt-4 border-t border-edge">
				<Button variant="ghost" onclick={() => mediaStore.selectSeries(null)}>
					Close
				</Button>
			</div>
		</div>
	</div>
{/if}

<!-- Photo Lightbox Preview Modal -->
{#if mediaStore.selectedPhoto}
	{@const p = mediaStore.selectedPhoto}
	<div
		class="fixed inset-0 z-50 flex items-center justify-center p-3 sm:p-6 bg-black/85 backdrop-blur-md animate-fade-in"
		role="dialog"
		aria-modal="true"
		aria-labelledby="photo-preview-title"
	>
		<div class="relative w-full max-w-4xl bg-surface border border-edge rounded-2xl shadow-2xl overflow-hidden flex flex-col max-h-[90dvh]">
			<div class="flex items-center justify-between p-4 border-b border-edge bg-surface-inset">
				<div class="min-w-0">
					<h2 id="photo-preview-title" class="text-base font-bold text-ink truncate">{p.title}</h2>
					<div class="text-xs text-ink-muted flex flex-wrap gap-2 mt-0.5">
						{#if p.width && p.height}<span>{p.width} × {p.height}</span>{/if}
						{#if p.date_taken && !Number.isNaN(Date.parse(p.date_taken))}<span>• {new Date(p.date_taken).toLocaleDateString()}</span>{/if}
						{#if p.camera_make || p.camera_model}<span>• {[p.camera_make, p.camera_model].filter(Boolean).join(' ')}</span>{/if}
					</div>
				</div>
				<button
					type="button"
					class="text-ink-muted hover:text-ink p-1.5 rounded-lg hover:bg-surface-elevated transition-colors"
					onclick={() => mediaStore.selectPhoto(null)}
					aria-label="Close photo preview"
				>
					<svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12" />
					</svg>
				</button>
			</div>

			<div class="flex-1 bg-black flex items-center justify-center overflow-auto p-2 sm:p-4 min-h-[240px]">
				<img
					src={mediaApi.getPhotoUrl(p.id)}
					alt={p.title}
					class="max-w-full max-h-[65dvh] object-contain rounded-lg"
				/>
			</div>

			<div class="flex items-center justify-between p-3 sm:p-4 border-t border-edge bg-surface-inset text-xs">
				<span class="text-ink-muted truncate max-w-md">{p.file_id}</span>
				<div class="flex items-center gap-2 shrink-0">
					<a
						href={mediaApi.getPhotoUrl(p.id)}
						download={p.title}
						class="px-3 py-1.5 rounded-lg bg-accent text-accent-ink font-medium hover:bg-accent-hover transition-colors"
					>
						Download Original
					</a>
					<Button variant="ghost" size="sm" onclick={() => mediaStore.selectPhoto(null)}>
						Close
					</Button>
				</div>
			</div>
		</div>
	</div>
{/if}
