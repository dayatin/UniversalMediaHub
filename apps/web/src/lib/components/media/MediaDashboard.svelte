<script lang="ts">
	import { onMount } from 'svelte';
	import { auth } from '../../stores/auth.svelte';
	import { mediaStore } from '../../stores/media.svelte';
	import PosterCard from './PosterCard.svelte';
	import MediaScannerModal from './MediaScannerModal.svelte';
	import Button from '../Button.svelte';
	import Badge from '../Badge.svelte';
	import type { Movie, Series } from '../../types/media';

	interface Props {
		onPlayMedia?: (mediaId: string, versionId?: string) => void;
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

	function handlePlay(mediaId: string, versionId?: string) {
		if (onPlayMedia) {
			onPlayMedia(mediaId, versionId);
		}
	}
</script>

<div class="space-y-8 animate-fade-in pb-12">
	<!-- Top Bar: Domains, Filters, and Actions -->
	<div class="flex flex-col md:flex-row md:items-center justify-between gap-4 bg-slate-900/60 border border-slate-800/80 rounded-2xl p-4 backdrop-blur-md">
		<!-- Domain Navigation Tabs -->
		<div class="flex items-center space-x-1.5 overflow-x-auto pb-1 md:pb-0" role="tablist">
			<button
				type="button"
				role="tab"
				aria-selected={mediaStore.activeDomain === 'movies'}
				class="px-4 py-2 rounded-xl text-xs font-semibold transition-all duration-200 {mediaStore.activeDomain === 'movies' ? 'bg-blue-600 text-white shadow-lg shadow-blue-600/30' : 'text-slate-400 hover:text-slate-200 hover:bg-slate-800'}"
				onclick={() => { mediaStore.activeDomain = 'movies'; }}
			>
				Movies ({mediaStore.movies.length})
			</button>
			<button
				type="button"
				role="tab"
				aria-selected={mediaStore.activeDomain === 'series'}
				class="px-4 py-2 rounded-xl text-xs font-semibold transition-all duration-200 {mediaStore.activeDomain === 'series' ? 'bg-blue-600 text-white shadow-lg shadow-blue-600/30' : 'text-slate-400 hover:text-slate-200 hover:bg-slate-800'}"
				onclick={() => { mediaStore.activeDomain = 'series'; void mediaStore.loadSeries(); }}
			>
				TV Series ({mediaStore.series.length})
			</button>
			<button
				type="button"
				role="tab"
				aria-selected={mediaStore.activeDomain === 'music'}
				class="px-4 py-2 rounded-xl text-xs font-semibold transition-all duration-200 {mediaStore.activeDomain === 'music' ? 'bg-blue-600 text-white shadow-lg shadow-blue-600/30' : 'text-slate-400 hover:text-slate-200 hover:bg-slate-800'}"
				onclick={() => { mediaStore.activeDomain = 'music'; void mediaStore.loadTracks(); }}
			>
				Music ({mediaStore.tracks.length})
			</button>
			<button
				type="button"
				role="tab"
				aria-selected={mediaStore.activeDomain === 'photos'}
				class="px-4 py-2 rounded-xl text-xs font-semibold transition-all duration-200 {mediaStore.activeDomain === 'photos' ? 'bg-blue-600 text-white shadow-lg shadow-blue-600/30' : 'text-slate-400 hover:text-slate-200 hover:bg-slate-800'}"
				onclick={() => { mediaStore.activeDomain = 'photos'; void mediaStore.loadPhotos(); }}
			>
				Photos ({mediaStore.photos.length})
			</button>
		</div>

		<!-- Search, Genre Filter & Scanner Button -->
		<div class="flex items-center space-x-2.5">
			<!-- Search Input -->
			<div class="relative flex-1 md:w-56">
				<input
					type="text"
					bind:value={mediaStore.searchQuery}
					placeholder="Search catalog..."
					class="w-full pl-8 pr-3 py-1.5 bg-slate-950/70 border border-slate-700/80 rounded-xl text-xs text-slate-100 placeholder-slate-500 focus:outline-none focus:border-blue-500"
				/>
				<svg class="w-3.5 h-3.5 text-slate-500 absolute left-2.5 top-2.5 pointer-events-none" fill="none" stroke="currentColor" viewBox="0 0 24 24">
					<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z" />
				</svg>
			</div>

			<!-- Genre Dropdown (Movies & Series only) -->
			{#if mediaStore.activeDomain === 'movies' || mediaStore.activeDomain === 'series'}
				<select
					bind:value={mediaStore.selectedGenre}
					class="px-2.5 py-1.5 bg-slate-950/70 border border-slate-700/80 rounded-xl text-xs text-slate-200 focus:outline-none focus:border-blue-500"
				>
					<option value="">All Genres</option>
					{#each mediaStore.allGenres as genre}
						<option value={genre}>{genre}</option>
					{/each}
				</select>
			{/if}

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
		<div class="relative w-full rounded-3xl overflow-hidden bg-slate-950 border border-slate-800 shadow-2xl min-h-[340px] md:min-h-[420px] flex items-end p-6 md:p-10">
			<!-- Background Artwork / Backdrop -->
			{#if hero.backdrop_path || hero.poster_path}
				<div class="absolute inset-0 z-0">
					<img
						src={hero.backdrop_path || hero.poster_path}
						alt={hero.title}
						class="w-full h-full object-cover object-center opacity-40 blur-xs scale-105"
					/>
					<div class="absolute inset-0 bg-gradient-to-t from-slate-950 via-slate-950/80 to-transparent"></div>
					<div class="absolute inset-0 bg-gradient-to-r from-slate-950 via-slate-950/70 to-transparent"></div>
				</div>
			{/if}

			<!-- Spotlight Content -->
			<div class="relative z-10 max-w-2xl space-y-3">
				<div class="flex items-center space-x-2">
					<Badge variant="info">Spotlight</Badge>
					{#if hero.content_rating}
						<span class="px-2 py-0.5 rounded text-[10px] font-bold bg-slate-800/80 text-slate-300 border border-slate-700">
							{hero.content_rating}
						</span>
					{/if}
					{#if hero.release_year}
						<span class="text-xs text-slate-400 font-medium">{hero.release_year}</span>
					{/if}
					{#if hero.duration_secs > 0}
						<span class="text-xs text-slate-400">• {mediaStore.formatDuration(hero.duration_secs)}</span>
					{/if}
					{#if mediaStore.getResolutionBadge(hero.versions)}
						<span class="px-1.5 py-0.5 rounded text-[10px] font-bold bg-blue-500/20 text-blue-400 border border-blue-500/30">
							{mediaStore.getResolutionBadge(hero.versions)}
						</span>
					{/if}
				</div>

				<h1 class="text-2xl md:text-4xl font-extrabold text-white tracking-tight">
					{hero.title}
				</h1>

				{#if hero.tagline}
					<p class="text-xs md:text-sm font-medium text-blue-300 italic">
						"{hero.tagline}"
					</p>
				{/if}

				{#if hero.overview}
					<p class="text-xs md:text-sm text-slate-300 line-clamp-3 max-w-xl">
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
				<h2 class="text-base font-bold text-slate-100 flex items-center space-x-2">
					<svg class="w-4 h-4 text-blue-400" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M14.752 11.168l-3.197-2.132A1 1 0 0010 9.87v4.263a1 1 0 001.555.832l3.197-2.132a1 1 0 000-1.664z" />
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M21 12a9 9 0 11-18 0 9 9 0 0118 0z" />
					</svg>
					<span>Continue Watching</span>
				</h2>
				<span class="text-xs text-slate-400">{mediaStore.continueWatching.length} in progress</span>
			</div>

			<div class="flex space-x-4 overflow-x-auto pb-3 pt-1">
				{#each mediaStore.continueWatching as item}
					<div class="w-48 flex-shrink-0">
						<PosterCard
							title={item.media_id}
							subtitle="{Math.round(item.progress_ratio * 100)}% • {mediaStore.formatDuration(item.duration_secs - item.position_secs)} left"
							progressRatio={item.progress_ratio}
							onPlay={() => handlePlay(item.media_id)}
							onClick={() => handlePlay(item.media_id)}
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
				<h2 class="text-base font-bold text-slate-100 flex items-center space-x-2">
					<svg class="w-4 h-4 text-blue-400" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M9 5l7 7-7 7" />
					</svg>
					<span>Next Up</span>
				</h2>
				<span class="text-xs text-slate-400">{mediaStore.nextUp.length} episodes</span>
			</div>

			<div class="grid grid-cols-1 sm:grid-cols-2 md:grid-cols-3 lg:grid-cols-4 gap-4">
				{#each mediaStore.nextUp as ep}
					<div
						class="group relative bg-slate-900/60 border border-slate-800 hover:border-blue-500/50 rounded-xl overflow-hidden p-3 cursor-pointer transition-all duration-300"
						role="button"
						tabindex="0"
						onclick={() => handlePlay(ep.id, ep.versions[0]?.version_id)}
						onkeydown={(e) => { if (e.key === 'Enter') handlePlay(ep.id, ep.versions[0]?.version_id); }}
					>
						<div class="flex items-start justify-between">
							<div>
								<span class="text-[10px] font-bold text-blue-400 uppercase tracking-wider">
									S{ep.season_number} • E{ep.episode_number}
								</span>
								<h3 class="text-sm font-semibold text-slate-100 group-hover:text-blue-400 transition-colors line-clamp-1 mt-0.5">
									{ep.title}
								</h3>
							</div>
							<div class="w-8 h-8 rounded-full bg-blue-600/20 text-blue-400 group-hover:bg-blue-600 group-hover:text-white flex items-center justify-center transition-colors">
								<svg class="w-4 h-4 ml-0.5 fill-current" viewBox="0 0 24 24">
									<path d="M8 5v14l11-7z" />
								</svg>
							</div>
						</div>
						{#if ep.overview}
							<p class="text-xs text-slate-400 line-clamp-2 mt-2">
								{ep.overview}
							</p>
						{/if}
					</div>
				{/each}
			</div>
		</div>
	{/if}

	<!-- Active Domain Catalog View -->
	<div class="space-y-4">
		<div class="flex items-center justify-between border-b border-slate-800/80 pb-2">
			<h2 class="text-lg font-bold text-slate-100 capitalize">
				{mediaStore.activeDomain === 'series' ? 'TV Shows' : mediaStore.activeDomain}
			</h2>
			<span class="text-xs text-slate-400">
				{#if mediaStore.activeDomain === 'movies'}
					Showing {mediaStore.filteredMovies.length} movies
				{:else if mediaStore.activeDomain === 'series'}
					Showing {mediaStore.filteredSeries.length} series
				{:else if mediaStore.activeDomain === 'music'}
					Showing {mediaStore.filteredTracks.length} tracks
				{:else if mediaStore.activeDomain === 'photos'}
					Showing {mediaStore.filteredPhotos.length} photos
				{/if}
			</span>
		</div>

		<!-- Movies Grid -->
		{#if mediaStore.activeDomain === 'movies'}
			{#if mediaStore.filteredMovies.length > 0}
				<div class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 gap-4">
					{#each mediaStore.filteredMovies as movie}
						<PosterCard
							title={movie.title}
							subtitle="{movie.release_year || ''}{movie.duration_secs ? ` • ${mediaStore.formatDuration(movie.duration_secs)}` : ''}"
							posterPath={movie.poster_path}
							resolutionBadge={mediaStore.getResolutionBadge(movie.versions)}
							communityRating={movie.community_rating}
							onPlay={() => handlePlay(movie.id, movie.versions[0]?.version_id)}
							onClick={() => mediaStore.selectMovie(movie)}
						/>
					{/each}
				</div>
			{:else}
				<div class="text-center py-16 bg-slate-900/30 rounded-2xl border border-slate-800/60 p-8">
					<svg class="w-12 h-12 text-slate-600 mx-auto mb-3" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M7 4v16M17 4v16M3 8h4m10 0h4M3 12h18M3 16h4m10 0h4M4 20h16a1 1 0 001-1V5a1 1 0 00-1-1H4a1 1 0 00-1 1v14a1 1 0 001 1z" />
					</svg>
					<h3 class="text-base font-semibold text-slate-300">No movies found</h3>
					<p class="text-xs text-slate-500 max-w-sm mx-auto mt-1 mb-4">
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

		<!-- TV Series Grid -->
		{:else if mediaStore.activeDomain === 'series'}
			{#if mediaStore.filteredSeries.length > 0}
				<div class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6 gap-4">
					{#each mediaStore.filteredSeries as show}
						<PosterCard
							title={show.title}
							subtitle="{show.first_aired_year || ''}{show.seasons.length ? ` • ${show.seasons.length} Season${show.seasons.length > 1 ? 's' : ''}` : ''}"
							posterPath={show.poster_path}
							communityRating={show.community_rating}
							onClick={() => mediaStore.selectSeries(show)}
						/>
					{/each}
				</div>
			{:else}
				<div class="text-center py-16 bg-slate-900/30 rounded-2xl border border-slate-800/60 p-8">
					<svg class="w-12 h-12 text-slate-600 mx-auto mb-3" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M9.75 17L9 20l-1 1h8l-1-1-.75-3M3 13h18M5 17h14a2 2 0 002-2V5a2 2 0 00-2-2H5a2 2 0 00-2 2v10a2 2 0 002 2z" />
					</svg>
					<h3 class="text-base font-semibold text-slate-300">No TV series found</h3>
					<p class="text-xs text-slate-500 max-w-sm mx-auto mt-1 mb-4">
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

		<!-- Music Tracks Table View -->
		{:else if mediaStore.activeDomain === 'music'}
			{#if mediaStore.filteredTracks.length > 0}
				<div class="bg-slate-900/50 border border-slate-800 rounded-xl overflow-hidden">
					<table class="w-full text-left text-xs">
						<thead class="bg-slate-950/80 text-slate-400 font-semibold uppercase tracking-wider border-b border-slate-800">
							<tr>
								<th class="py-3 px-4 w-12 text-center">#</th>
								<th class="py-3 px-4">Title</th>
								<th class="py-3 px-4">Artist</th>
								<th class="py-3 px-4">Album</th>
								<th class="py-3 px-4 w-24 text-right">Duration</th>
								<th class="py-3 px-4 w-16 text-center">Play</th>
							</tr>
						</thead>
						<tbody class="divide-y divide-slate-800/60">
							{#each mediaStore.filteredTracks as track, idx}
								<tr class="hover:bg-slate-800/40 transition-colors group">
									<td class="py-3 px-4 text-center text-slate-500 font-mono">{track.track_number || idx + 1}</td>
									<td class="py-3 px-4 font-medium text-slate-200 group-hover:text-blue-400">{track.title}</td>
									<td class="py-3 px-4 text-slate-400">{track.artist}</td>
									<td class="py-3 px-4 text-slate-400">{track.album}</td>
									<td class="py-3 px-4 text-right text-slate-400 font-mono">{mediaStore.formatDuration(track.duration_secs)}</td>
									<td class="py-3 px-4 text-center">
										<button
											type="button"
											class="p-1.5 rounded-full text-slate-400 hover:text-white hover:bg-blue-600 transition-colors"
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
			{:else}
				<div class="text-center py-16 bg-slate-900/30 rounded-2xl border border-slate-800/60 p-8">
					<svg class="w-12 h-12 text-slate-600 mx-auto mb-3" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M9 19V6l12-3v13M9 19c0 1.105-1.343 2-3 2s-3-.895-3-2 1.343-2 3-2 3 .895 3 2zm12-3c0 1.105-1.343 2-3 2s-3-.895-3-2 1.343-2 3-2 3 .895 3 2zM9 10l12-3" />
					</svg>
					<h3 class="text-base font-semibold text-slate-300">No music tracks found</h3>
					<p class="text-xs text-slate-500 max-w-sm mx-auto mt-1 mb-4">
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
						<div class="group relative rounded-xl overflow-hidden bg-slate-900 border border-slate-800 aspect-square">
							<div class="w-full h-full flex items-center justify-center bg-slate-950 text-slate-600">
								<svg class="w-8 h-8 opacity-40" fill="none" stroke="currentColor" viewBox="0 0 24 24">
									<path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M4 16l4.586-4.586a2 2 0 012.828 0L16 16m-2-2l1.586-1.586a2 2 0 012.828 0L20 14m-6-6h.01M6 20h12a2 2 0 002-2V6a2 2 0 00-2-2H6a2 2 0 00-2 2v12a2 2 0 002 2z" />
								</svg>
							</div>
							<div class="absolute inset-x-0 bottom-0 p-2 bg-gradient-to-t from-black/80 to-transparent">
								<div class="text-xs font-medium text-slate-200 truncate">{photo.title}</div>
								{#if photo.width && photo.height}
									<div class="text-[10px] text-slate-400">{photo.width} × {photo.height}</div>
								{/if}
							</div>
						</div>
					{/each}
				</div>
			{:else}
				<div class="text-center py-16 bg-slate-900/30 rounded-2xl border border-slate-800/60 p-8">
					<svg class="w-12 h-12 text-slate-600 mx-auto mb-3" fill="none" stroke="currentColor" viewBox="0 0 24 24">
						<path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M4 16l4.586-4.586a2 2 0 012.828 0L16 16m-2-2l1.586-1.586a2 2 0 012.828 0L20 14m-6-6h.01M6 20h12a2 2 0 002-2V6a2 2 0 00-2-2H6a2 2 0 00-2 2v12a2 2 0 002 2z" />
					</svg>
					<h3 class="text-base font-semibold text-slate-300">No photos found</h3>
					<p class="text-xs text-slate-500 max-w-sm mx-auto mt-1 mb-4">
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
		<div class="relative w-full max-w-2xl bg-slate-900 border border-slate-800 rounded-2xl shadow-2xl p-6 overflow-hidden max-h-[90vh] overflow-y-auto">
			<div class="flex items-start justify-between pb-4 border-b border-slate-800">
				<div>
					<h2 id="movie-details-title" class="text-xl font-bold text-slate-100">{m.title}</h2>
					<div class="flex items-center space-x-2 text-xs text-slate-400 mt-1">
						{#if m.release_year}<span>{m.release_year}</span>{/if}
						{#if m.duration_secs}<span>• {mediaStore.formatDuration(m.duration_secs)}</span>{/if}
						{#if m.content_rating}<span class="px-1.5 py-0.2 bg-slate-800 rounded font-semibold text-slate-300">{m.content_rating}</span>{/if}
					</div>
				</div>
				<button
					type="button"
					class="text-slate-400 hover:text-slate-200 p-1.5 rounded-lg hover:bg-slate-800 transition-colors"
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
					<p class="text-xs text-blue-300 italic font-medium">"{m.tagline}"</p>
				{/if}

				{#if m.overview}
					<p class="text-sm text-slate-300 leading-relaxed">{m.overview}</p>
				{/if}

				{#if m.genres && m.genres.length > 0}
					<div class="flex flex-wrap gap-1.5">
						{#each m.genres as g}
							<span class="px-2 py-0.5 rounded text-xs bg-slate-800 text-slate-300 border border-slate-700/60 font-medium">{g}</span>
						{/each}
					</div>
				{/if}

				{#if m.versions && m.versions.length > 0}
					<div class="space-y-2">
						<span class="text-xs font-semibold text-slate-400 uppercase tracking-wider">Available Versions (FR-MED-005)</span>
						<div class="space-y-1.5">
							{#each m.versions as v}
								<div class="flex items-center justify-between p-2.5 rounded-lg bg-slate-950/60 border border-slate-800 text-xs">
									<div class="flex items-center space-x-2">
										<span class="font-bold text-blue-400">{v.resolution}</span>
										<span class="text-slate-300 font-mono">{v.video_codec}</span>
										{#if v.hdr && v.hdr !== 'Sdr' && v.hdr !== 'None'}
											<span class="px-1.5 py-0.2 bg-amber-500/20 text-amber-300 rounded font-semibold text-[10px]">{v.hdr}</span>
										{/if}
										<span class="text-slate-500">({Math.round(v.bitrate_kbps / 1000)} Mbps)</span>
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

			<div class="flex items-center justify-end pt-4 border-t border-slate-800">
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
		<div class="relative w-full max-w-2xl bg-slate-900 border border-slate-800 rounded-2xl shadow-2xl p-6 overflow-hidden max-h-[90vh] overflow-y-auto">
			<div class="flex items-start justify-between pb-4 border-b border-slate-800">
				<div>
					<h2 id="series-details-title" class="text-xl font-bold text-slate-100">{s.title}</h2>
					<div class="flex items-center space-x-2 text-xs text-slate-400 mt-1">
						{#if s.first_aired_year}<span>{s.first_aired_year}</span>{/if}
						{#if s.network}<span>• {s.network}</span>{/if}
						{#if s.status}<span class="px-1.5 py-0.2 bg-slate-800 rounded font-semibold text-slate-300">{s.status}</span>{/if}
					</div>
				</div>
				<button
					type="button"
					class="text-slate-400 hover:text-slate-200 p-1.5 rounded-lg hover:bg-slate-800 transition-colors"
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
					<p class="text-sm text-slate-300 leading-relaxed">{s.overview}</p>
				{/if}

				<!-- Seasons & Episodes -->
				{#if s.seasons && s.seasons.length > 0}
					<div class="space-y-3">
						<span class="text-xs font-semibold text-slate-400 uppercase tracking-wider">Seasons & Episodes</span>
						{#each s.seasons as season}
							<div class="bg-slate-950/60 border border-slate-800 rounded-xl p-3 space-y-2">
								<div class="font-bold text-xs text-blue-400 uppercase tracking-wider">
									{season.title || `Season ${season.season_number}`} ({season.episodes.length} Episodes)
								</div>
								<div class="space-y-1">
									{#each season.episodes as ep}
										<div class="flex items-center justify-between p-2 rounded hover:bg-slate-900 transition-colors text-xs">
											<div class="flex items-center space-x-2 truncate">
												<span class="text-slate-500 font-mono">E{ep.episode_number}</span>
												<span class="text-slate-200 font-medium truncate">{ep.title}</span>
											</div>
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
									{/each}
								</div>
							</div>
						{/each}
					</div>
				{/if}
			</div>

			<div class="flex items-center justify-end pt-4 border-t border-slate-800">
				<Button variant="ghost" onclick={() => mediaStore.selectSeries(null)}>
					Close
				</Button>
			</div>
		</div>
	</div>
{/if}
